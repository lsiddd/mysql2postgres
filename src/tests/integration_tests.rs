use super::{create_test_converter, read_output_file, assert_basic_conversion};

#[test]
fn test_basic_conversion() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE `users` (
        `id` int(11) NOT NULL AUTO_INCREMENT,
        `name` varchar(255) DEFAULT NULL,
        PRIMARY KEY (`id`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8;
    
    INSERT INTO `users` VALUES (1,'John'),(2,'Jane');
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    let stats = converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    assert_basic_conversion(&output, &stats);
    assert_eq!(stats.tables_created, 1);
    assert_eq!(stats.inserts_converted, 1);
    
    Ok(())
}

#[test]
fn test_complex_table_schema() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE `complex_table` (
        `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
        `uuid` char(36) NOT NULL,
        `title` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
        `description` longtext COLLATE utf8mb4_unicode_ci,
        `price` decimal(8,2) NOT NULL DEFAULT '0.00',
        `discount_percent` float(5,2) DEFAULT NULL,
        `status` enum('active','inactive','pending') NOT NULL DEFAULT 'pending',
        `tags` set('new','featured','sale','clearance') DEFAULT NULL,
        `metadata` json DEFAULT NULL,
        `thumbnail` mediumblob,
        `created_at` timestamp NULL DEFAULT NULL,
        `updated_at` timestamp NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
        `deleted_at` datetime DEFAULT NULL,
        PRIMARY KEY (`id`),
        UNIQUE KEY `uuid_unique` (`uuid`),
        KEY `idx_status` (`status`),
        KEY `idx_created_at` (`created_at`),
        FULLTEXT KEY `idx_fulltext` (`title`,`description`)
    ) ENGINE=InnoDB AUTO_INCREMENT=1001 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC COMMENT='Product catalog table';
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // Check complex type conversions
    assert!(output.contains("BIGSERIAL"));  // BIGINT AUTO_INCREMENT
    assert!(output.contains("CHAR(36)"));   // UUID field
    assert!(output.contains("VARCHAR(255)"));
    assert!(output.contains("TEXT"));       // LONGTEXT -> TEXT
    assert!(output.contains("DECIMAL(8,2)"));
    assert!(output.contains("REAL"));       // FLOAT -> REAL
    
    // Note: DOUBLE PRECISION test removed as this table only has FLOAT, not DOUBLE
    // If we need to test DOUBLE conversion, we should add it to the test data
    assert!(output.contains("VARCHAR(255)")); // ENUM -> VARCHAR(255)
    assert!(output.contains("TEXT"));       // SET -> TEXT
    assert!(output.contains("JSONB"));      // JSON -> JSONB
    assert!(output.contains("BYTEA"));      // MEDIUMBLOB -> BYTEA
    assert!(output.contains("TIMESTAMP"));  // MySQL TIMESTAMP -> PostgreSQL TIMESTAMP
    
    // Check that MySQL-specific options are removed
    assert!(!output.contains("ENGINE=InnoDB"));
    assert!(!output.contains("AUTO_INCREMENT=1001"));
    assert!(!output.contains("DEFAULT CHARSET=utf8mb4"));
    assert!(!output.contains("COLLATE=utf8mb4_unicode_ci"));
    assert!(!output.contains("ROW_FORMAT=DYNAMIC"));
    assert!(!output.contains("COMMENT="));
    
    // Check that indexes are commented out
    assert!(output.contains("-- INDEX"));
    assert!(output.contains("-- UNIQUE INDEX"));
    assert!(output.contains("-- FULLTEXT INDEX"));
    
    Ok(())
}

#[test]
fn test_large_insert_statements() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    CREATE TABLE `batch_table` (`id` INT AUTO_INCREMENT, `data` TEXT, PRIMARY KEY (`id`));
    
    INSERT INTO `batch_table` (`data`) VALUES 
    ('row1'),('row2'),('row3'),('row4'),('row5'),
    ('row6'),('row7'),('row8'),('row9'),('row10');
    
    INSERT IGNORE INTO `batch_table` (`data`) VALUES ('duplicate') ON DUPLICATE KEY UPDATE `data` = VALUES(`data`);
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    let stats = converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // Check multi-row insert is preserved
    assert!(output.contains("('row1'),('row2'),('row3')"));
    
    // Check INSERT IGNORE and ON DUPLICATE KEY are handled
    assert!(output.contains("INSERT INTO \"batch_table\""));
    assert!(!output.contains("INSERT IGNORE"));
    assert!(!output.contains("ON DUPLICATE KEY UPDATE"));
    
    assert_eq!(stats.inserts_converted, 2);
    
    Ok(())
}

#[test]
fn test_skip_mysql_specific_statements() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = r#"
    /*!40101 SET @OLD_CHARACTER_SET_CLIENT=@@CHARACTER_SET_CLIENT */;
    SET SQL_MODE = "NO_AUTO_VALUE_ON_ZERO";
    LOCK TABLES `test` WRITE;
    INSERT INTO test VALUES (1);
    UNLOCK TABLES;
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // These should be commented out or skipped
    assert!(output.contains("-- SKIPPED:"));
    // The INSERT should still be there
    assert!(output.contains("INSERT INTO test VALUES (1);"));
    
    Ok(())
}

#[test]
fn test_utf8_and_encoding() -> Result<(), Box<dyn std::error::Error>> {
    let mysql_dump = "CREATE TABLE `测试表` (`姓名` varchar(255), `年龄` int);\nINSERT INTO `测试表` VALUES ('张三', 25), ('李四', 30);";
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // Check UTF-8 characters are preserved
    assert!(output.contains("\"测试表\""));
    assert!(output.contains("\"姓名\""));
    assert!(output.contains("\"年龄\""));
    assert!(output.contains("'张三'"));
    assert!(output.contains("'李四'"));
    
    Ok(())
}

#[test]
fn test_parallel_processing_correctness() -> Result<(), Box<dyn std::error::Error>> {
    // Test that parallel processing doesn't affect correctness
    let mysql_dump = r#"
    CREATE TABLE `users` (
        `id` int(11) NOT NULL AUTO_INCREMENT,
        `name` varchar(255) DEFAULT NULL,
        PRIMARY KEY (`id`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8;
    
    INSERT INTO `users` VALUES (1,'John');
    INSERT INTO `users` VALUES (2,'Jane');
    INSERT INTO `users` VALUES (3,'Bob');
    "#;
    
    let (converter, _temp_dir, output_file) = create_test_converter(mysql_dump)?;
    let stats = converter.convert()?;
    let output = read_output_file(&output_file)?;
    
    // All INSERT statements should be converted
    assert_eq!(stats.inserts_converted, 3);
    assert!(output.contains("INSERT INTO \"users\" VALUES (1,'John');"));
    assert!(output.contains("INSERT INTO \"users\" VALUES (2,'Jane');"));
    assert!(output.contains("INSERT INTO \"users\" VALUES (3,'Bob');"));
    
    Ok(())
}