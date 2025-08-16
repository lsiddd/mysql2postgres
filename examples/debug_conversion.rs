use mysql2postgres::MySQLToPostgreSQLConverter;
use std::fs;
use tempfile::TempDir;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Test the complex schema to see FULLTEXT conversion
    let mysql_dump = r#"
        CREATE TABLE `complex_table` (
            `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
            PRIMARY KEY (`id`),
            UNIQUE KEY `uuid_unique` (`uuid`),
            KEY `idx_status` (`status`),
            FULLTEXT KEY `idx_fulltext` (`title`,`description`)
        ) ENGINE=InnoDB;
        "#;
    
    let temp_dir = TempDir::new()?;
    let input_file = temp_dir.path().join("test_input.sql");
    let output_file = temp_dir.path().join("test_output.sql");
    
    fs::write(&input_file, mysql_dump)?;
    
    let converter = MySQLToPostgreSQLConverter::new(&input_file, &output_file, 8192)?;
    let stats = converter.convert()?;
    
    let output = fs::read_to_string(&output_file)?;
    println!("=== FULL OUTPUT ===");
    println!("{}", output);
    println!("\n=== STATS ===");
    println!("{:?}", stats);
    
    println!("\n=== CHECKS ===");
    println!("Contains -- INDEX: {}", output.contains("-- INDEX"));
    println!("Contains -- UNIQUE INDEX: {}", output.contains("-- UNIQUE INDEX"));
    println!("Contains -- FULLTEXT INDEX: {}", output.contains("-- FULLTEXT INDEX"));
    
    Ok(())
}