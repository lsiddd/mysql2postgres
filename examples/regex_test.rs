use regex::Regex;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let unique_key_regex = Regex::new(r"(?i)\bUNIQUE\s+KEY\s+`?(\w+)`?\s*\(([^)]+)\)")?;
    let key_regex = Regex::new(r"(?i)\bKEY\s+`?(\w+)`?\s*\(([^)]+)\)")?;
    
    let test_lines = vec![
        "UNIQUE KEY `uuid_unique` (`uuid`),",
        "KEY `idx_status` (`status`),",
        "            UNIQUE KEY `uuid_unique` (`uuid`),",
        "            KEY `idx_status` (`status`),",
    ];
    
    for line in test_lines {
        println!("Testing: {}", line);
        println!("  UNIQUE KEY matches: {}", unique_key_regex.is_match(line));
        println!("  KEY matches: {}", key_regex.is_match(line));
        
        if unique_key_regex.is_match(line) {
            let result = unique_key_regex.replace_all(line, "-- UNIQUE INDEX $1 ($2)");
            println!("  UNIQUE result: {}", result);
        }
        if key_regex.is_match(line) {
            let result = key_regex.replace_all(line, "-- INDEX $1 ($2)");
            println!("  KEY result: {}", result);
        }
        println!();
    }
    
    Ok(())
}