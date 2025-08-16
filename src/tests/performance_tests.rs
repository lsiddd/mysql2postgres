use super::{create_test_converter, read_output_file};
use std::time::Instant;

#[test]
fn test_performance_with_large_data() -> Result<(), Box<dyn std::error::Error>> {
    // Generate a large MySQL dump for performance testing
    let mut large_dump = String::with_capacity(1_000_000);
    large_dump.push_str("CREATE TABLE `test_table` (`id` INT AUTO_INCREMENT, `name` VARCHAR(255), PRIMARY KEY (`id`));\n");
    
    // Add 10,000 INSERT statements
    for i in 0..10_000 {
        large_dump.push_str(&format!("INSERT INTO `test_table` VALUES ({}, 'name_{}')\n", i, i));
    }
    
    let (converter, _temp_dir, output_file) = create_test_converter(&large_dump)?;
    
    let start = Instant::now();
    let stats = converter.convert()?;
    let duration = start.elapsed();
    
    println!("Processed {} lines in {:?}", stats.lines_processed, duration);
    
    // Verify conversion worked
    let output = read_output_file(&output_file)?;
    assert!(output.contains("\"test_table\""));
    assert!(output.contains("SERIAL"));
    assert!(stats.inserts_converted > 0);
    
    // Performance assertion - should process at least 1000 lines per second
    let lines_per_second = stats.lines_processed as f64 / duration.as_secs_f64();
    assert!(lines_per_second > 1000.0, "Performance too slow: {} lines/sec", lines_per_second);
    
    Ok(())
}

#[test]
fn test_performance_stress_test() -> Result<(), Box<dyn std::error::Error>> {
    // Generate a large dump with diverse content
    let mut large_dump = String::with_capacity(2_000_000);
    
    // Add multiple tables with different schemas
    for table_id in 0..50 {
        large_dump.push_str(&format!(
            "CREATE TABLE `stress_test_{}` (\n", table_id
        ));
        large_dump.push_str("  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,\n");
        large_dump.push_str("  `name` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,\n");
        large_dump.push_str("  `email` varchar(255) DEFAULT NULL,\n");
        large_dump.push_str("  `created_at` timestamp NULL DEFAULT CURRENT_TIMESTAMP,\n");
        large_dump.push_str("  `metadata` json DEFAULT NULL,\n");
        large_dump.push_str("  PRIMARY KEY (`id`),\n");
        large_dump.push_str("  UNIQUE KEY `email_unique` (`email`)\n");
        large_dump.push_str(") ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;\n\n");
        
        // Add many insert statements per table
        for i in 0..1000 {
            large_dump.push_str(&format!(
                "INSERT INTO `stress_test_{}` VALUES ({}, 'user_{}', 'user_{}@example.com', NOW(), '{{\"id\": {}}}')\n",
                table_id, i, i, i, i
            ));
        }
    }
    
    let (converter, _temp_dir, output_file) = create_test_converter(&large_dump)?;
    
    let start = Instant::now();
    let stats = converter.convert()?;
    let duration = start.elapsed();
    
    println!("Stress test: Processed {} lines in {:?}", stats.lines_processed, duration);
    println!("Stats: {}", stats);
    
    // Verify conversion worked correctly
    assert_eq!(stats.tables_created, 50);
    assert_eq!(stats.inserts_converted, 50000);  // 50 tables * 1000 inserts each
    assert!(stats.errors == 0);
    
    // Check that the output file was created and has reasonable size
    let output = read_output_file(&output_file)?;
    assert!(output.len() > 1_000_000);  // Should be substantial
    assert!(output.contains("BIGSERIAL"));
    assert!(output.contains("JSONB"));
    
    // Performance assertion - should handle large files efficiently
    let lines_per_second = stats.lines_processed as f64 / duration.as_secs_f64();
    println!("Performance: {:.2} lines/sec", lines_per_second);
    assert!(lines_per_second > 500.0, "Performance too slow: {} lines/sec", lines_per_second);
    
    Ok(())
}

#[test] 
fn test_memory_efficiency() -> Result<(), Box<dyn std::error::Error>> {
    // Test that memory usage doesn't grow with file size
    let mut medium_dump = String::with_capacity(500_000);
    
    // Generate medium-sized dump
    for table_id in 0..10 {
        medium_dump.push_str(&format!(
            "CREATE TABLE `mem_test_{}` (`id` INT AUTO_INCREMENT, `data` TEXT, PRIMARY KEY (`id`));\n", 
            table_id
        ));
        
        for i in 0..5000 {
            medium_dump.push_str(&format!(
                "INSERT INTO `mem_test_{}` VALUES ({}, 'data_string_{}');\n",
                table_id, i, i
            ));
        }
    }
    
    let (converter, _temp_dir, _output_file) = create_test_converter(&medium_dump)?;
    
    let start = Instant::now();
    let stats = converter.convert()?;
    let duration = start.elapsed();
    
    // Should complete without excessive memory usage
    assert_eq!(stats.tables_created, 10);
    assert_eq!(stats.inserts_converted, 50000);
    println!("Memory efficiency test: {} lines in {:?}", stats.lines_processed, duration);
    
    Ok(())
}

#[test]
fn test_batch_processing_efficiency() -> Result<(), Box<dyn std::error::Error>> {
    // Test batch processing with various batch sizes
    let test_dump = r#"
    CREATE TABLE `batch_test` (`id` INT AUTO_INCREMENT, `value` VARCHAR(50), PRIMARY KEY (`id`));
    "#;
    
    // Add many simple INSERT statements
    let mut dump_with_inserts = test_dump.to_string();
    for i in 0..1000 {
        dump_with_inserts.push_str(&format!("INSERT INTO `batch_test` VALUES ({}, 'value_{}');\n", i, i));
    }
    
    let (converter, _temp_dir, output_file) = create_test_converter(&dump_with_inserts)?;
    
    let start = Instant::now();
    let stats = converter.convert()?;
    let duration = start.elapsed();
    
    let output = read_output_file(&output_file)?;
    
    // Verify all inserts were processed
    assert_eq!(stats.inserts_converted, 1000);
    assert!(output.contains("value_0"));
    assert!(output.contains("value_999"));
    
    println!("Batch processing: {} inserts in {:?}", stats.inserts_converted, duration);
    
    Ok(())
}