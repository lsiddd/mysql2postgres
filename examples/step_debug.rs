use mysql2postgres::MySQLToPostgreSQLConverter;
use std::fs;
use tempfile::TempDir;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let line = "KEY `idx_status` (`status`),";
    
    let temp_dir = TempDir::new()?;
    let input_file = temp_dir.path().join("test_input.sql");
    let output_file = temp_dir.path().join("test_output.sql");
    
    fs::write(&input_file, line)?;
    
    let converter = MySQLToPostgreSQLConverter::new(&input_file, &output_file, 8192)?;
    let stats = converter.convert()?;
    
    let output = fs::read_to_string(&output_file)?;
    println!("Full output:");
    println!("{}", output);
    println!("\nStats: {:?}", stats);
    
    Ok(())
}