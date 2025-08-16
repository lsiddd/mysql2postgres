use regex::Regex;
use aho_corasick::AhoCorasick;
use std::collections::HashMap;
use std::sync::OnceLock;
use crate::error::Result;

/// Pre-compiled patterns for efficient MySQL to PostgreSQL conversion
pub struct CompiledPatterns {
    pub type_mappings: Vec<(Regex, &'static str)>,
    pub function_mappings: Vec<(Regex, &'static str)>,
    pub skip_patterns: Vec<Regex>,
    pub create_table_regex: Regex,
    pub insert_regex: Regex,
    pub quote_regex: Regex,
    pub bigint_auto_inc_regex: Regex,
    pub auto_inc_regex: Regex,
    pub insert_ignore_regex: Regex,
    pub duplicate_key_regex: Regex,
    pub key_regex: Regex,
    pub unique_key_regex: Regex,
    pub fulltext_regex: Regex,
    pub zero_datetime_regex: Regex,
    pub zero_date_regex: Regex,
    pub mysql_options: Vec<Regex>,
    pub space_regex: Regex,
    pub comma_regex: Regex,
    pub trailing_comma_regex: Regex,
    // Fast string matching for common patterns
    pub mysql_keywords: AhoCorasick,
    pub skip_prefixes: HashMap<&'static str, bool>,
}

static PATTERNS: OnceLock<CompiledPatterns> = OnceLock::new();

impl CompiledPatterns {
    /// Create and compile all patterns used for conversion
    fn new() -> Result<Self> {
        // Type mappings - using static strings to avoid allocations
        let type_mapping_defs = vec![
            (r"(?i)\bTINYINT(?:\(\d+\))?\s*(?:UNSIGNED)?", "SMALLINT"),
            (r"(?i)\bSMALLINT(?:\(\d+\))?\s*(?:UNSIGNED)?", "SMALLINT"),
            (r"(?i)\bMEDIUMINT(?:\(\d+\))?\s*(?:UNSIGNED)?", "INTEGER"),
            (r"(?i)\bBIGINT(?:\(\d+\))?\s*(?:UNSIGNED)?", "BIGINT"),
            (r"(?i)\bINT(?:\(\d+\))?\s*(?:UNSIGNED)?\b", "INTEGER"),
            (r"(?i)\bDECIMAL\((\d+),(\d+)\)", "DECIMAL($1,$2)"),
            (r"(?i)\bNUMERIC\((\d+),(\d+)\)", "NUMERIC($1,$2)"),
            (r"(?i)\bFLOAT(?:\(\d+,\d+\))?", "REAL"),
            (r"(?i)\bDOUBLE(?:\(\d+,\d+\))?", "DOUBLE PRECISION"),
            (r"(?i)\bVARCHAR\((\d+)\)", "VARCHAR($1)"),
            (r"(?i)\bCHAR\((\d+)\)", "CHAR($1)"),
            (r"(?i)\bTEXT", "TEXT"),
            (r"(?i)\bTINYTEXT", "TEXT"),
            (r"(?i)\bMEDIUMTEXT", "TEXT"),
            (r"(?i)\bLONGTEXT", "TEXT"),
            (r"(?i)\bBINARY\((\d+)\)", "BYTEA"),
            (r"(?i)\bVARBINARY\((\d+)\)", "BYTEA"),
            (r"(?i)\bBLOB", "BYTEA"),
            (r"(?i)\bTINYBLOB", "BYTEA"),
            (r"(?i)\bMEDIUMBLOB", "BYTEA"),
            (r"(?i)\bLONGBLOB", "BYTEA"),
            (r"(?i)\bDATETIME", "TIMESTAMP"),
            (r"(?i)\bTIMESTAMP", "TIMESTAMP"),
            (r"(?i)\bDATE", "DATE"),
            (r"(?i)\bTIME", "TIME"),
            (r"(?i)\bYEAR(?:\(\d+\))?", "SMALLINT"),
            (r"(?i)\bBOOL(?:EAN)?", "BOOLEAN"),
            (r"(?i)\bBIT(?:\(\d+\))?", "BOOLEAN"),
            (r"(?i)\bJSON", "JSONB"),
            (r"(?i)\bENUM\([^)]+\)", "VARCHAR(255)"),
            (r"(?i)\bSET\([^)]+\)", "TEXT"),
        ];

        let mut type_mappings = Vec::with_capacity(type_mapping_defs.len());
        for (pattern, replacement) in type_mapping_defs {
            type_mappings.push((Regex::new(pattern)?, replacement));
        }

        // Function mappings
        let function_mapping_defs = vec![
            (r"(?i)\bNOW\(\)", "NOW()"),
            (r"(?i)\bCURDATE\(\)", "CURRENT_DATE"),
            (r"(?i)\bCURTIME\(\)", "CURRENT_TIME"),
            (r"(?i)\bUNIX_TIMESTAMP\(\)", "EXTRACT(EPOCH FROM NOW())"),
            (r"(?i)\bCONCAT\(", "CONCAT("),
            (r"(?i)\bIFNULL\(([^,]+),([^)]+)\)", "COALESCE($1,$2)"),
            (r"(?i)\bIF\(([^,]+),([^,]+),([^)]+)\)", "CASE WHEN $1 THEN $2 ELSE $3 END"),
        ];

        let mut function_mappings = Vec::with_capacity(function_mapping_defs.len());
        for (pattern, replacement) in function_mapping_defs {
            function_mappings.push((Regex::new(pattern)?, replacement));
        }

        // Skip patterns
        let skip_pattern_defs = vec![
            r"(?i)^\s*/\*!\d+.*\*/\s*;?\s*$",
            r"(?i)^\s*SET\s+",
            r"(?i)^\s*LOCK\s+TABLES\s+",
            r"(?i)^\s*UNLOCK\s+TABLES\s*;?\s*$",
            r"(?i)^\s*/\*.*\*/\s*;?\s*$",
        ];

        let mut skip_patterns = Vec::with_capacity(skip_pattern_defs.len());
        for pattern in skip_pattern_defs {
            skip_patterns.push(Regex::new(pattern)?);
        }

        // MySQL options patterns
        let mysql_option_defs = vec![
            r"(?i)\bENGINE\s*=\s*\w+",
            r"(?i)\bDEFAULT\s+CHARSET\s*=\s*\w+",
            r"(?i)\bCOLLATE\s*=\s*\w+",
            r"(?i)\bCOLLATE\s+[a-zA-Z0-9_]+",
            r"(?i)\bAUTO_INCREMENT\s*=\s*\d+",
            r"(?i)\bROW_FORMAT\s*=\s*\w+",
            r"(?i)\bCOMMENT\s*=\s*'[^']*'",
            r#"(?i)\bCOMMENT\s*=\s*"[^"]*""#,
            r"(?i)\bON\s+UPDATE\s+CURRENT_TIMESTAMP",
        ];

        let mut mysql_options = Vec::with_capacity(mysql_option_defs.len());
        for option in mysql_option_defs {
            mysql_options.push(Regex::new(option)?);
        }

        // Build fast keyword matcher for MySQL-specific keywords
        let mysql_keyword_patterns = vec![
            "ENGINE=", "DEFAULT CHARSET=", "COLLATE=", "AUTO_INCREMENT=",
            "ROW_FORMAT=", "COMMENT=", "INSERT IGNORE", "ON DUPLICATE KEY",
            "LOCK TABLES", "UNLOCK TABLES", "SET ", "/*!"  
        ];
        let mysql_keywords = AhoCorasick::new(mysql_keyword_patterns)?;
        
        // Build fast prefix lookup for skip patterns
        let mut skip_prefixes = HashMap::new();
        skip_prefixes.insert("SET ", true);
        skip_prefixes.insert("LOCK ", true);
        skip_prefixes.insert("UNLOCK ", true);
        skip_prefixes.insert("/*!", true);
        skip_prefixes.insert("-- ", false); // comments we want to keep
        
        Ok(Self {
            type_mappings,
            function_mappings,
            skip_patterns,
            create_table_regex: Regex::new(r"(?i)^\s*CREATE\s+TABLE\b")?,
            insert_regex: Regex::new(r"(?i)^\s*INSERT\s+")?,
            quote_regex: Regex::new(r"`([^`]+)`")?,
            bigint_auto_inc_regex: Regex::new(r"(?i)(`?\w+`?)\s+BIGINT\s*(?:\(\d+\))?\s*(?:unsigned\s+)?(?:NOT\s+NULL\s+)?AUTO_INCREMENT\b")?,
            auto_inc_regex: Regex::new(r"(?i)(`?\w+`?)\s+(?:TINYINT|SMALLINT|MEDIUMINT|INT|INTEGER)\s*(?:\(\d+\))?\s*(?:NOT\s+NULL\s+)?AUTO_INCREMENT\b")?,
            insert_ignore_regex: Regex::new(r"(?i)\bINSERT\s+IGNORE\s+INTO\b")?,
            duplicate_key_regex: Regex::new(r"(?i)\s+ON\s+DUPLICATE\s+KEY\s+UPDATE\s+.*")?,
            key_regex: Regex::new(r"(?i)\b(?:KEY|INDEX)\s+`?(\w+)`?\s*\(([^)]+)\)")?,
            unique_key_regex: Regex::new(r"(?i)\bUNIQUE\s+KEY\s+`?(\w+)`?\s*\(([^)]+)\)")?,
            fulltext_regex: Regex::new(r"(?i)^\s*FULLTEXT\s+KEY\s+.*$")?,
            zero_datetime_regex: Regex::new(r"(?i)DEFAULT\s+'0000-00-00\s+00:00:00'")?,
            zero_date_regex: Regex::new(r"(?i)DEFAULT\s+'0000-00-00'")?,
            mysql_options,
            space_regex: Regex::new(r"  +")?,
            comma_regex: Regex::new(r",\s*,")?,
            trailing_comma_regex: Regex::new(r",\s*(\)|$)")?,
            mysql_keywords,
            skip_prefixes,
        })
    }

    /// Get the global compiled patterns instance
    pub fn get() -> &'static CompiledPatterns {
        PATTERNS.get_or_init(|| CompiledPatterns::new().expect("Failed to compile patterns"))
    }
}