use std::path::Path;
use std::process::Command;
use log::{info, warn};
use crate::error::{ConversionError, Result};

/// PostgreSQL output validation functionality
pub struct PostgreSQLValidator;

impl PostgreSQLValidator {
    /// Validate PostgreSQL output file syntax
    pub fn validate_output<P: AsRef<Path>>(output_file: P) -> Result<bool> {
        info!("Validating PostgreSQL output...");
        
        // Check if psql is available for syntax validation
        let psql_check = Command::new("psql")
            .arg("--version")
            .output();
            
        if psql_check.is_err() {
            return Err(ConversionError::Conversion(
                "psql not found - cannot validate PostgreSQL syntax. Install PostgreSQL client tools for validation.".to_string()
            ));
        }
        
        // Create a temporary database connection string for validation
        // We'll just do syntax validation without connecting to a real DB
        let validation_result = Command::new("psql")
            .arg("-f")
            .arg(output_file.as_ref())
            .arg("--echo-errors")
            .arg("--quiet")
            .arg("--no-psqlrc")
            .arg("--set")
            .arg("ON_ERROR_STOP=on")
            .arg("--dry-run")
            .env("PGHOST", "")
            .env("PGPORT", "")
            .env("PGUSER", "")
            .env("PGDATABASE", "")
            .output();
            
        match validation_result {
            Ok(output) => {
                if output.status.success() {
                    Ok(true)
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    warn!("PostgreSQL validation failed: {}", stderr);
                    Ok(false)
                }
            }
            Err(e) => {
                warn!("Failed to run PostgreSQL validation: {}", e);
                // Try alternative validation approach - basic SQL parsing
                Self::basic_sql_validation(output_file)
            }
        }
    }
    
    /// Basic SQL syntax validation without external tools
    fn basic_sql_validation<P: AsRef<Path>>(output_file: P) -> Result<bool> {
        info!("Running basic SQL syntax validation...");
        
        let content = std::fs::read_to_string(output_file)?;
        let mut issues = 0;
        
        // Check for common PostgreSQL syntax issues
        for (line_num, line) in content.lines().enumerate() {
            // Check for MySQL-specific remnants
            if line.contains("`") && !line.starts_with("--") {
                warn!("Line {}: Found backticks (MySQL syntax) in: {}", line_num + 1, line.trim());
                issues += 1;
            }
            
            // Check for ENGINE= or other MySQL table options
            if (line.contains("ENGINE=") || line.contains("CHARSET=") || line.contains("AUTO_INCREMENT=")) 
                && !line.starts_with("--") {
                warn!("Line {}: Found MySQL table options in: {}", line_num + 1, line.trim());
                issues += 1;
            }
            
            // Check for unmatched parentheses in CREATE TABLE statements
            if line.trim_start().starts_with("CREATE TABLE") {
                let open_parens = line.matches('(').count();
                let close_parens = line.matches(')').count();
                if open_parens != close_parens && line.trim().ends_with(';') {
                    warn!("Line {}: Unmatched parentheses in CREATE TABLE: {}", line_num + 1, line.trim());
                    issues += 1;
                }
            }
        }
        
        if issues == 0 {
            info!("Basic validation passed - no obvious syntax issues found");
            Ok(true)
        } else {
            warn!("Basic validation found {} potential issues", issues);
            Ok(false)
        }
    }
}