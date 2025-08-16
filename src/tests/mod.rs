use crate::{MySQLToPostgreSQLConverter, ConversionStats};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

mod integration_tests;
mod unit_tests;
mod performance_tests;

/// Helper function to create a test converter with given input content
pub fn create_test_converter(input_content: &str) -> Result<(MySQLToPostgreSQLConverter, TempDir, std::path::PathBuf), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let input_file = temp_dir.path().join("test_input.sql");
    let output_file = temp_dir.path().join("test_output.sql");
    
    fs::write(&input_file, input_content)?;
    
    let converter = MySQLToPostgreSQLConverter::new(&input_file, &output_file, 8192)?;
    Ok((converter, temp_dir, output_file))
}

/// Helper function to read output file content
pub fn read_output_file(output_file: &Path) -> Result<String, Box<dyn std::error::Error>> {
    Ok(fs::read_to_string(output_file)?)
}

/// Common test assertions for basic functionality
pub fn assert_basic_conversion(output: &str, stats: &ConversionStats) {
    // Check conversions
    assert!(output.contains("\"users\""));
    assert!(output.contains("SERIAL"));
    assert!(output.contains("VARCHAR(255)"));
    assert!(!output.contains("ENGINE=InnoDB"));
    assert!(!output.contains("DEFAULT CHARSET=utf8"));
    
    // Check stats
    assert!(stats.tables_created > 0);
    assert!(stats.lines_processed > 0);
}