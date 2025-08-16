use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use mysql2postgres::MySQLToPostgreSQLConverter;
use std::fs;
use tempfile::TempDir;

fn generate_mysql_dump(tables: usize, inserts_per_table: usize) -> String {
    let mut dump = String::with_capacity(tables * inserts_per_table * 100);
    
    for table_id in 0..tables {
        // Create table statement
        dump.push_str(&format!(
            "CREATE TABLE `table_{}` (\n", table_id
        ));
        dump.push_str("  `id` int(11) NOT NULL AUTO_INCREMENT,\n");
        dump.push_str("  `name` varchar(255) DEFAULT NULL,\n");
        dump.push_str("  `email` varchar(255) DEFAULT NULL,\n");
        dump.push_str("  `created_at` datetime DEFAULT '0000-00-00 00:00:00',\n");
        dump.push_str("  `is_active` tinyint(1) DEFAULT '1',\n");
        dump.push_str("  `balance` decimal(10,2) DEFAULT '0.00',\n");
        dump.push_str("  `metadata` json DEFAULT NULL,\n");
        dump.push_str("  PRIMARY KEY (`id`),\n");
        dump.push_str("  KEY `idx_email` (`email`),\n");
        dump.push_str("  UNIQUE KEY `idx_unique_email` (`email`)\n");
        dump.push_str(") ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;\n\n");
        
        // Insert statements
        for i in 0..inserts_per_table {
            dump.push_str(&format!(
                "INSERT INTO `table_{}` VALUES ({}, 'user_{}', 'user_{}@example.com', NOW(), 1, 123.45, '{{\"key\": \"value\"}}')\n",
                table_id, i, i, i
            ));
        }
        dump.push_str("\n");
    }
    
    dump
}

fn bench_conversion_small(c: &mut Criterion) {
    let mysql_dump = generate_mysql_dump(1, 100);
    
    c.bench_function("conversion_small_100_lines", |b| {
        b.iter(|| {
            let temp_dir = TempDir::new().unwrap();
            let input_file = temp_dir.path().join("input.sql");
            let output_file = temp_dir.path().join("output.sql");
            
            fs::write(&input_file, &mysql_dump).unwrap();
            
            let converter = MySQLToPostgreSQLConverter::new(&input_file, &output_file, 8192).unwrap();
            black_box(converter.convert().unwrap());
        });
    });
}

fn bench_conversion_medium(c: &mut Criterion) {
    let mysql_dump = generate_mysql_dump(5, 1000);
    
    c.bench_function("conversion_medium_5k_lines", |b| {
        b.iter(|| {
            let temp_dir = TempDir::new().unwrap();
            let input_file = temp_dir.path().join("input.sql");
            let output_file = temp_dir.path().join("output.sql");
            
            fs::write(&input_file, &mysql_dump).unwrap();
            
            let converter = MySQLToPostgreSQLConverter::new(&input_file, &output_file, 8192).unwrap();
            black_box(converter.convert().unwrap());
        });
    });
}

fn bench_conversion_large(c: &mut Criterion) {
    let mysql_dump = generate_mysql_dump(10, 10000);
    
    c.bench_function("conversion_large_100k_lines", |b| {
        b.iter(|| {
            let temp_dir = TempDir::new().unwrap();
            let input_file = temp_dir.path().join("input.sql");
            let output_file = temp_dir.path().join("output.sql");
            
            fs::write(&input_file, &mysql_dump).unwrap();
            
            let converter = MySQLToPostgreSQLConverter::new(&input_file, &output_file, 8192).unwrap();
            black_box(converter.convert().unwrap());
        });
    });
}

fn bench_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("throughput");
    
    for size in [1000, 5000, 10000, 50000].iter() {
        let mysql_dump = generate_mysql_dump(1, *size);
        
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("lines_per_second", size), size, |b, &size| {
            b.iter(|| {
                let temp_dir = TempDir::new().unwrap();
                let input_file = temp_dir.path().join("input.sql");
                let output_file = temp_dir.path().join("output.sql");
                
                fs::write(&input_file, &mysql_dump).unwrap();
                
                let converter = MySQLToPostgreSQLConverter::new(&input_file, &output_file, 8192).unwrap();
                black_box(converter.convert().unwrap());
            });
        });
    }
    
    group.finish();
}

fn bench_regex_patterns(c: &mut Criterion) {
    let test_lines = vec![
        "CREATE TABLE `users` (`id` int(11) NOT NULL AUTO_INCREMENT, `name` varchar(255));",
        "INSERT INTO `users` VALUES (1, 'John Doe', 'john@example.com');",
        "  `created_at` datetime DEFAULT '0000-00-00 00:00:00',",
        "  `is_active` tinyint(1) DEFAULT '1',",
        "  UNIQUE KEY `idx_email` (`email`)",
        "/*!40101 SET @OLD_CHARACTER_SET_CLIENT=@@CHARACTER_SET_CLIENT */;",
    ];
    
    c.bench_function("regex_pattern_matching", |b| {
        b.iter(|| {
            let temp_dir = TempDir::new().unwrap();
            let input_file = temp_dir.path().join("input.sql");
            let output_file = temp_dir.path().join("output.sql");
            
            let content = test_lines.join("\n");
            fs::write(&input_file, &content).unwrap();
            
            let converter = MySQLToPostgreSQLConverter::new(&input_file, &output_file, 8192).unwrap();
            black_box(converter.convert().unwrap());
        });
    });
}

criterion_group!(
    benches,
    bench_conversion_small,
    bench_conversion_medium,
    bench_conversion_large,
    bench_throughput,
    bench_regex_patterns
);
criterion_main!(benches);