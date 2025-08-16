use thiserror::Error;

/// Errors that can occur during MySQL to PostgreSQL conversion
#[derive(Error, Debug)]
pub enum ConversionError {
    /// IO operation failed
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    /// Regex compilation or matching failed
    #[error("Regex error: {0}")]
    Regex(#[from] regex::Error),
    
    /// AhoCorasick pattern compilation failed
    #[error("AhoCorasick build error: {0}")]
    AhoCorasick(#[from] aho_corasick::BuildError),
    
    /// General conversion error with custom message
    #[error("Conversion error: {0}")]
    Conversion(String),
}

/// Result type alias for conversion operations
pub type Result<T> = std::result::Result<T, ConversionError>;