use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tempfile::NamedTempFile;
use log::{debug, info};
use rayon::prelude::*;
use memchr::memmem;

use crate::error::{ConversionError, Result};
use crate::stats::ConversionStats;
use crate::patterns::CompiledPatterns;
use crate::reader::OptimizedStreamReader;
use crate::batch::{LineBatch, LineType};
use crate::validation::PostgreSQLValidator;

/// Main converter for MySQL to PostgreSQL conversion
pub struct MySQLToPostgreSQLConverter {
    input_source: String,
    output_file: Option<PathBuf>,
    batch_size: usize,
    validate_output: AtomicBool,
    use_stdout: bool,
    use_stdin: bool,
    remove_mysql_comments: bool,
}

impl MySQLToPostgreSQLConverter {
    /// Create a new converter for file output
    pub fn new<P: AsRef<Path>>(
        input_source: &str,
        output_file: P,
        chunk_size: usize,
        remove_mysql_comments: bool,
    ) -> Result<Self> {
        // Initialize patterns once
        CompiledPatterns::get();

        Ok(Self {
            input_source: input_source.to_string(),
            output_file: Some(output_file.as_ref().to_path_buf()),
            batch_size: std::cmp::max(5000, chunk_size / 4), // Larger adaptive batch size
            validate_output: AtomicBool::new(true),
            use_stdout: false,
            use_stdin: input_source == "-",
            remove_mysql_comments,
        })
    }
    
    /// Create a new converter for stdout output
    pub fn new_with_stdout(
        input_source: &str,
        chunk_size: usize,
        remove_mysql_comments: bool,
    ) -> Result<Self> {
        // Initialize patterns once
        CompiledPatterns::get();

        Ok(Self {
            input_source: input_source.to_string(),
            output_file: None,
            batch_size: std::cmp::max(5000, chunk_size / 4), // Larger adaptive batch size
            validate_output: AtomicBool::new(false), // Disable validation for stdout mode
            use_stdout: true,
            use_stdin: input_source == "-",
            remove_mysql_comments,
        })
    }
    
    /// Enable or disable output validation
    pub fn with_validation(self, validate: bool) -> Self {
        self.validate_output.store(validate, Ordering::Relaxed);
        self
    }

    /// Categorize a line for optimized processing
    fn categorize_line(&self, line: &str) -> LineType {
        if line.trim().is_empty() {
            return LineType::Empty;
        }
        
        let patterns = CompiledPatterns::get();
        
        // Fast path using prefix lookup  
        for (prefix, should_skip) in &patterns.skip_prefixes {
            if line.starts_with(prefix) {
                return if *should_skip { LineType::Skip } else { LineType::Regular };
            }
        }
        
        // Fast keyword search using Aho-Corasick
        if patterns.mysql_keywords.is_match(line) {
            // More detailed classification for MySQL keywords
            if patterns.create_table_regex.is_match(line) {
                return LineType::CreateTable;
            } else if patterns.insert_regex.is_match(line) {
                return LineType::Insert;
            } else {
                // Check if it's a skip pattern
                for pattern in &patterns.skip_patterns {
                    if pattern.is_match(line) {
                        return LineType::Skip;
                    }
                }
            }
        } else {
            // Quick check for CREATE/INSERT without MySQL keywords
            if patterns.create_table_regex.is_match(line) {
                return LineType::CreateTable;
            } else if patterns.insert_regex.is_match(line) {
                return LineType::Insert;
            }
        }
        
        LineType::Regular
    }

    /// Convert MySQL data types to PostgreSQL equivalents
    fn convert_data_types(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        let mut converted_line = line.to_string();
        
        for (regex, replacement) in &patterns.type_mappings {
            if regex.is_match(&converted_line) {
                converted_line = regex.replace_all(&converted_line, *replacement).to_string();
            }
        }
        
        converted_line
    }

    /// Convert MySQL functions to PostgreSQL equivalents
    fn convert_functions(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        let mut converted_line = line.to_string();
        
        for (regex, replacement) in &patterns.function_mappings {
            if regex.is_match(&converted_line) {
                converted_line = regex.replace_all(&converted_line, *replacement).to_string();
            }
        }
        
        converted_line
    }

    /// Convert MySQL backtick quotes to PostgreSQL double quotes
    fn convert_quotes(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        patterns.quote_regex.replace_all(line, "\"$1\"").to_string()
    }

    /// Handle AUTO_INCREMENT conversion to SERIAL types
    fn handle_auto_increment(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        
        // Handle BIGINT AUTO_INCREMENT first (more specific)
        let mut converted_line = patterns.bigint_auto_inc_regex.replace_all(line, "$1 BIGSERIAL").to_string();
        
        // Handle other integer types with AUTO_INCREMENT
        converted_line = patterns.auto_inc_regex.replace_all(&converted_line, "$1 SERIAL").to_string();
        
        converted_line
    }

    /// Remove MySQL-specific options from any line
    fn remove_mysql_options(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        let mut converted_line = line.to_string();
        
        // Remove MySQL-specific table options
        for option_regex in &patterns.mysql_options {
            if option_regex.is_match(&converted_line) {
                converted_line = option_regex.replace_all(&converted_line, "").to_string();
            }
        }
        
        converted_line
    }

    /// Handle CREATE TABLE statement conversions
    fn handle_create_table(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        let mut converted_line = line.to_string();
        
        // Remove MySQL-specific table options
        converted_line = self.remove_mysql_options(&converted_line);
        
        // Clean up multiple spaces and commas (but don't destroy single spaces)
        // converted_line = patterns.space_regex.replace_all(&converted_line, " ").to_string();
        converted_line = patterns.comma_regex.replace_all(&converted_line, ",").to_string();
        // Handle trailing commas more comprehensively
        converted_line = patterns.trailing_comma_regex.replace_all(&converted_line, "$1").to_string();
        // Additional cleanup for edge cases where commas are followed by newlines
        converted_line = converted_line.replace(",\n)", "\n)");
        
        converted_line.trim().to_string()
    }

    /// Handle INSERT statement conversions
    fn handle_insert_statements(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        let mut converted_line = patterns.insert_ignore_regex.replace_all(line, "INSERT INTO").to_string();
        // Remove ON DUPLICATE KEY UPDATE clause completely (PostgreSQL uses different approach)
        converted_line = patterns.duplicate_key_regex.replace_all(&converted_line, ";").to_string();
        converted_line
    }

    /// Handle index and key definitions
    fn handle_indexes_and_keys(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        let mut converted_line = line.to_string();
        
        // Handle FULLTEXT KEY first (most specific)
        if patterns.fulltext_regex.is_match(&converted_line) {
            if self.remove_mysql_comments {
                return String::new(); // Remove the line entirely
            } else {
                converted_line = patterns.fulltext_regex.replace_all(&converted_line, "-- FULLTEXT INDEX (not supported in PostgreSQL)").to_string();
            }
        }
        // Check UNIQUE KEY (more specific than regular KEY)
        else if patterns.unique_key_regex.is_match(&converted_line) {
            if self.remove_mysql_comments {
                return String::new(); // Remove the line entirely
            } else {
                converted_line = patterns.unique_key_regex.replace_all(&converted_line, "-- UNIQUE INDEX $1 ($2)").to_string();
            }
        }
        // Then check regular KEY 
        else if patterns.key_regex.is_match(&converted_line) {
            if self.remove_mysql_comments {
                return String::new(); // Remove the line entirely
            } else {
                converted_line = patterns.key_regex.replace_all(&converted_line, "-- INDEX $1 ($2)").to_string();
            }
        }
        
        converted_line
    }

    /// Handle constraint conversions
    fn handle_constraints(&self, line: &str) -> String {
        let patterns = CompiledPatterns::get();
        let mut converted_line = patterns.zero_datetime_regex.replace_all(line, "DEFAULT '1970-01-01 00:00:00'").to_string();
        converted_line = patterns.zero_date_regex.replace_all(&converted_line, "DEFAULT '1970-01-01'").to_string();
        converted_line
    }

    /// Check if a line should be skipped
    fn should_skip_line(&self, line: &str) -> bool {
        let patterns = CompiledPatterns::get();
        
        // Fast path: check for common patterns using memchr
        if line.is_empty() {
            return false;
        }

        // Use memchr for fast byte searching before regex
        if memmem::find(line.as_bytes(), b"SET ").is_some() 
            || memmem::find(line.as_bytes(), b"LOCK ").is_some()
            || memmem::find(line.as_bytes(), b"UNLOCK ").is_some()
            || memmem::find(line.as_bytes(), b"/*!").is_some() {
            
            for pattern in &patterns.skip_patterns {
                if pattern.is_match(line) {
                    return true;
                }
            }
        }
        
        false
    }

    /// Convert a single line from MySQL to PostgreSQL format
    fn convert_line(&self, line: &str, stats: &mut ConversionStats) -> Option<String> {
        let original_line = line.trim();
        
        // Skip empty lines
        if original_line.is_empty() {
            return Some(line.to_string());
        }
        
        // Skip lines that should be ignored
        if self.should_skip_line(original_line) {
            debug!("Skipping line: {}...", &original_line[..std::cmp::min(50, original_line.len())]);
            return Some(format!("-- SKIPPED: {}", line));
        }
        
        let patterns = CompiledPatterns::get();
        let mut converted_line = line.to_string();
        
        // Apply conversions based on statement type
        if patterns.create_table_regex.is_match(&converted_line) {
            // For CREATE TABLE statements, apply all conversions
            converted_line = self.handle_auto_increment(&converted_line);
            converted_line = self.convert_data_types(&converted_line);
            converted_line = self.convert_quotes(&converted_line);
            converted_line = self.convert_functions(&converted_line);
            converted_line = self.handle_indexes_and_keys(&converted_line);
            converted_line = self.handle_constraints(&converted_line);
            converted_line = self.handle_create_table(&converted_line);
            stats.tables_created += 1;
        } else if patterns.insert_regex.is_match(&converted_line) {
            converted_line = self.handle_insert_statements(&converted_line);
            converted_line = self.convert_quotes(&converted_line);
            converted_line = self.convert_functions(&converted_line);
            stats.inserts_converted += 1;
        } else {
            // For all lines (including column definitions within CREATE TABLE)
            // Handle indexes and keys BEFORE quotes conversion to preserve backticks
            converted_line = self.handle_indexes_and_keys(&converted_line);
            // If the line was removed (empty), skip it
            if converted_line.is_empty() {
                return None;
            }
            // Handle AUTO_INCREMENT BEFORE converting data types to avoid conflicts
            converted_line = self.handle_auto_increment(&converted_line);
            converted_line = self.convert_data_types(&converted_line);
            converted_line = self.convert_quotes(&converted_line);
            converted_line = self.convert_functions(&converted_line);
            converted_line = self.handle_constraints(&converted_line);
            // Remove MySQL-specific options from all lines (but not the heavy cleanup)
            converted_line = self.remove_mysql_options(&converted_line);
            // Also handle ON DUPLICATE KEY in any line that might contain it
            converted_line = self.handle_insert_statements(&converted_line);
        }
        
        Some(converted_line)
    }

    /// Process a batch of lines in parallel
    fn process_batch(&self, batch: &mut LineBatch) -> Vec<String> {
        let batch_lines: Vec<_> = batch.lines.drain(..).collect();
        
        // Process lines in parallel for CPU-intensive conversions
        let results: Vec<_> = batch_lines
            .into_par_iter()
            .enumerate()
            .map(|(index, (_original_line_number, line, _line_type))| {
                let mut local_stats = ConversionStats::default();
                local_stats.lines_processed = 1;
                
                match self.convert_line(&line, &mut local_stats) {
                    Some(converted_line) => (index, Ok::<String, String>(converted_line), local_stats),
                    None => (index, Ok::<String, String>(String::new()), local_stats), // Line was intentionally removed
                }
            })
            .collect();

        // Collect results in order and aggregate stats
        let mut ordered_results = vec![String::new(); results.len()];
        for (index, result, local_stats) in results {
            match result {
                Ok(converted_line) => {
                    ordered_results[index] = converted_line;
                    batch.stats.lines_processed += local_stats.lines_processed;
                    batch.stats.tables_created += local_stats.tables_created;
                    batch.stats.inserts_converted += local_stats.inserts_converted;
                    batch.stats.warnings += local_stats.warnings;
                }
                Err(e) => {
                    ordered_results[index] = format!("-- ERROR CONVERTING: {}", e);
                    batch.stats.errors += 1;
                }
            }
        }

        ordered_results
    }

    /// Main conversion method
    pub fn convert(&self) -> Result<ConversionStats> {
        if self.use_stdout {
            eprintln!("Starting conversion: {} -> stdout", if self.use_stdin { "stdin" } else { &self.input_source });
            self.convert_with_stdout()
        } else {
            eprintln!("Starting conversion: {} -> {}", if self.use_stdin { "stdin" } else { &self.input_source }, self.output_file.as_ref().unwrap().display());
            self.convert_with_file()
        }
    }

    /// Convert with stdout output
    fn convert_with_stdout(&self) -> Result<ConversionStats> {
        let stdout = std::io::stdout();
        let mut writer = BufWriter::with_capacity(65536, stdout.lock());
        self.convert_with_writer(&mut writer)
    }

    /// Convert with file output
    fn convert_with_file(&self) -> Result<ConversionStats> {
        let output_file = self.output_file.as_ref().unwrap();
        
        // Create output directory if it doesn't exist
        if let Some(output_dir) = output_file.parent() {
            std::fs::create_dir_all(output_dir)?;
        }
        
        // Use temporary file for atomic write
        let mut temp_file = NamedTempFile::new_in(
            output_file.parent().unwrap_or_else(|| Path::new("."))
        )?;
        
        let result = {
            let mut writer = BufWriter::with_capacity(65536, &mut temp_file);
            let result = self.convert_with_writer(&mut writer);
            
            // Flush the writer before persisting
            writer.flush()?;
            result
        };
        
        // Atomically move temp file to final location
        temp_file.persist(output_file).map_err(|e| {
            ConversionError::Io(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Failed to persist temporary file: {}", e)
            ))
        })?;
        
        result
    }

    /// Generic conversion with any writer
    fn convert_with_writer<W: Write>(&self, writer: &mut BufWriter<W>) -> Result<ConversionStats> {
        let mut total_stats = ConversionStats::default();
        
        // Write PostgreSQL-specific header
        writeln!(writer, "-- Converted from MySQL dump to PostgreSQL format")?;
        writeln!(writer, "-- Generated by MySQL to PostgreSQL Converter\n")?;
        writeln!(writer, "SET client_encoding = 'UTF8';")?;
        writeln!(writer, "SET standard_conforming_strings = on;\n")?;
        
        // Create optimized stream reader
        let line_reader = if self.use_stdin {
            OptimizedStreamReader::new_stdin().lines()
        } else {
            let file = File::open(&self.input_source)?;
            OptimizedStreamReader::new(file).lines()
        };
        
        let mut batch = LineBatch::new(self.batch_size);
        let mut line_number = 0;
        
        // Process file in batches with pre-categorization for better performance
        for line_result in line_reader {
            let line = line_result?;
            let line_type = self.categorize_line(&line);
            
            batch.add_line(line_number, line, line_type);
            line_number += 1;
            
            if batch.is_full(self.batch_size) {
                let converted_lines = self.process_batch(&mut batch);
                
                // Write batch results
                for converted_line in converted_lines {
                    if !converted_line.is_empty() && converted_line.trim() != "" {
                        writeln!(writer, "{}", converted_line)?;
                    }
                }
                
                // Update total stats
                total_stats.lines_processed += batch.stats.lines_processed;
                total_stats.tables_created += batch.stats.tables_created;
                total_stats.inserts_converted += batch.stats.inserts_converted;
                total_stats.warnings += batch.stats.warnings;
                total_stats.errors += batch.stats.errors;
                total_stats.fast_path_hits += batch.stats.fast_path_hits;
                
                if total_stats.lines_processed % 100000 == 0 {
                    if self.use_stdout {
                        eprintln!("Processed {} lines... ({}% fast path)", 
                                  total_stats.lines_processed,
                                  (total_stats.fast_path_hits * 100) / total_stats.lines_processed.max(1));
                    } else {
                        info!("Processed {} lines... ({}% fast path)", 
                              total_stats.lines_processed,
                              (total_stats.fast_path_hits * 100) / total_stats.lines_processed.max(1));
                    }
                }
                
                batch.clear();
            }
        }
        
        // Process remaining lines in batch
        if !batch.is_empty() {
            let converted_lines = self.process_batch(&mut batch);
            
            for converted_line in converted_lines {
                if !converted_line.is_empty() && converted_line.trim() != "" {
                    writeln!(writer, "{}", converted_line)?;
                }
            }
            
            total_stats.lines_processed += batch.stats.lines_processed;
            total_stats.tables_created += batch.stats.tables_created;
            total_stats.inserts_converted += batch.stats.inserts_converted;
            total_stats.warnings += batch.stats.warnings;
            total_stats.errors += batch.stats.errors;
            total_stats.fast_path_hits += batch.stats.fast_path_hits;
        }
        
        // Write footer
        writeln!(writer, "\n-- Conversion completed")?;
        
        if self.use_stdout {
            eprintln!("Conversion completed successfully!");
            eprintln!("Stats: {}", total_stats);
        } else {
            info!("Conversion completed successfully!");
            info!("Stats: {}", total_stats);
        }
        
        // Validate output if requested (only for file output, not stdout)
        if !self.use_stdout && self.validate_output.load(Ordering::Relaxed) {
            match PostgreSQLValidator::validate_output(self.output_file.as_ref().unwrap()) {
                Ok(true) => {
                    eprintln!("PostgreSQL validation passed!");
                    total_stats.validation_passed = true;
                }
                Ok(false) => {
                    eprintln!("PostgreSQL validation failed - output may contain syntax errors");
                    total_stats.validation_passed = false;
                }
                Err(e) => {
                    eprintln!("Could not validate PostgreSQL output: {}", e);
                    total_stats.validation_passed = false;
                }
            }
        }
        
        Ok(total_stats)
    }
}