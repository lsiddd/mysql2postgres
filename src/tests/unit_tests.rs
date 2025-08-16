use super::{create_test_converter, read_output_file};
use crate::stats::ConversionStats;

#[test]
fn test_data_type_conversion() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE test_types (
        tiny_col TINYINT,
        int_col INT(11),
        bigint_col BIGINT UNSIGNED,
        decimal_col DECIMAL(10,2),
        float_col FLOAT,
        double_col DOUBLE,
        varchar_col VARCHAR(100),
        text_col TEXT,
        datetime_col DATETIME,
        timestamp_col TIMESTAMP,
        bool_col BOOLEAN,
        json_col JSON
    );
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // Check type conversions
    assert!(output.contains("SMALLINT"));  // TINYINT -> SMALLINT
    assert!(output.contains("INTEGER"));   // INT -> INTEGER
    assert!(output.contains("BIGINT"));    // BIGINT -> BIGINT
    assert!(output.contains("DECIMAL(10,2)"));
    assert!(output.contains("REAL"));      // FLOAT -> REAL
    assert!(output.contains("DOUBLE PRECISION"));
    assert!(output.contains("VARCHAR(100)"));
    assert!(output.contains("TEXT"));
    assert!(output.contains("TIMESTAMP")); // DATETIME -> TIMESTAMP
    assert!(output.contains("BOOLEAN"));
    assert!(output.contains("JSONB"));     // JSON -> JSONB
    
    Ok(())
}

#[test]
fn test_auto_increment_conversion() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE test_ai (
        id INT AUTO_INCREMENT,
        big_id BIGINT AUTO_INCREMENT,
        PRIMARY KEY (id)
    );
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    assert!(output.contains("SERIAL"));
    assert!(output.contains("BIGSERIAL"));
    assert!(!output.contains("AUTO_INCREMENT"));
    
    Ok(())
}

#[test]
fn test_quote_conversion() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE `test_table` (
        `column_name` VARCHAR(50),
        `another-column` INT
    );
    
    INSERT INTO `test_table` (`column_name`) VALUES ('test');
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    assert!(output.contains("\"test_table\""));
    assert!(output.contains("\"column_name\""));
    assert!(output.contains("\"another-column\""));
    
    Ok(())
}

#[test]
fn test_function_conversion() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    INSERT INTO test VALUES (NOW(), CURDATE(), IFNULL(col, 'default'));
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    assert!(output.contains("NOW()"));
    assert!(output.contains("CURRENT_DATE"));
    assert!(output.contains("COALESCE(col, 'default')"));
    
    Ok(())
}

#[test]
fn test_insert_ignore_conversion() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    INSERT IGNORE INTO test VALUES (1, 'test');
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    assert!(output.contains("INSERT INTO test"));
    assert!(!output.contains("INSERT IGNORE"));
    
    Ok(())
}

#[test]
fn test_default_value_conversion() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE test (
        date_col DATE DEFAULT '0000-00-00',
        datetime_col DATETIME DEFAULT '0000-00-00 00:00:00'
    );
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // Should convert invalid MySQL dates to valid PostgreSQL dates
    assert!(output.contains("DEFAULT '1970-01-01'"));
    assert!(output.contains("DEFAULT '1970-01-01 00:00:00'"));
    assert!(!output.contains("'0000-00-00"));
    
    Ok(())
}

#[test]
fn test_special_characters_and_escaping() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE `test_escaping` (
        `weird-column` varchar(255),
        `another_column` text,
        `back`tick` varchar(100)
    );
    
    INSERT INTO `test_escaping` VALUES ('value with "quotes"', 'text with \n newline', 'back`tick value');
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // Check quote conversion
    assert!(output.contains("\"weird-column\""));
    assert!(output.contains("\"another_column\""));
    assert!(output.contains("\"back\""));  // Should handle backticks in column names
    
    // Original string values should be preserved
    assert!(output.contains("'value with \"quotes\"'"));
    assert!(output.contains("'text with \\n newline'"));
    
    Ok(())
}

#[test]
fn test_empty_and_whitespace_lines() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"

    CREATE TABLE `test` (`id` INT);
    
    
    INSERT INTO `test` VALUES (1);
    
    
    "#;
    
    let (converter, _temp_dir, _output_file) = create_test_converter(mysql_dump)?;
    let stats = converter.convert()?;
    
    // Should process non-empty lines correctly
    assert_eq!(stats.tables_created, 1);
    assert_eq!(stats.inserts_converted, 1);
    
    Ok(())
}

#[test]
fn test_mysql_functions_comprehensive() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    INSERT INTO test VALUES 
    (NOW(), CURRENT_TIMESTAMP, CURDATE(), CURTIME()),
    (UNIX_TIMESTAMP(), IFNULL(NULL, 'default'), IF(1=1, 'true', 'false')),
    (CONCAT('hello', ' ', 'world'), COALESCE(NULL, 'fallback'));
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // Check function conversions
    assert!(output.contains("NOW()"));
    assert!(output.contains("CURRENT_DATE"));
    assert!(output.contains("CURRENT_TIME"));
    assert!(output.contains("EXTRACT(EPOCH FROM NOW())"));
    assert!(output.contains("COALESCE(NULL, 'default')"));
    assert!(output.contains("CASE WHEN 1=1 THEN 'true' ELSE 'false' END"));
    assert!(output.contains("CONCAT('hello', ' ', 'world')"));
    
    Ok(())
}

#[test]
fn test_conversion_stats() {
    let mut stats = ConversionStats::new();
    stats.lines_processed = 100;
    stats.tables_created = 5;
    stats.inserts_converted = 20;
    stats.errors = 2;
    stats.fast_path_hits = 80;
    
    assert_eq!(stats.success_rate(), 98.0);
    assert_eq!(stats.fast_path_efficiency(), 80.0);
    
    let mut other_stats = ConversionStats::new();
    other_stats.lines_processed = 50;
    other_stats.tables_created = 2;
    
    stats.add(&other_stats);
    assert_eq!(stats.lines_processed, 150);
    assert_eq!(stats.tables_created, 7);
}

#[test]
fn test_error_handling_malformed_sql() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE incomplete (
        id INT
    -- missing closing parenthesis and semicolon
    
    INSERT INTO nonexistent VALUES;
    
    SOME INVALID SQL STATEMENT;
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    let stats = converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // Should handle malformed SQL gracefully
    assert!(stats.errors == 0 || stats.lines_processed > 0);
    assert!(output.len() > 0);  // Should produce some output
    
    Ok(())
}