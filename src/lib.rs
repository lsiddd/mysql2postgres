//! # mysql2postgres
//!
//! A high-performance, robust tool to convert MySQL dump files to PostgreSQL-compatible format.
//!
//! ## Features
//!
//! - **High Performance**: Multi-threaded processing with optimized streaming for large files
//! - **Comprehensive Conversion**: Handles data types, functions, constraints, and indexes
//! - **Flexible Output**: Write to file or stream to stdout
//! - **Validation**: Optional PostgreSQL syntax validation
//! - **Robust Error Handling**: Graceful handling of malformed SQL with detailed reporting
//! - **Memory Efficient**: Processes files in configurable chunks to handle large dumps
//!
//! ## Usage
//!
//! ```rust,no_run
//! use mysql2postgres::{MySQLToPostgreSQLConverter, ConversionStats};
//! use std::path::Path;
//!
//! // Convert to file
//! let converter = MySQLToPostgreSQLConverter::new(
//!     "input.sql",
//!     "output.sql", 
//!     8192
//! )?;
//! let stats = converter.convert()?;
//!
//! // Convert to stdout
//! let converter = MySQLToPostgreSQLConverter::new_with_stdout(
//!     "input.sql",
//!     8192
//! )?;
//! let stats = converter.convert()?;
//!
//! println!("Converted {} tables", stats.tables_created);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

pub mod error;
pub mod stats;
pub mod patterns;
pub mod reader;
pub mod batch;
pub mod converter;
pub mod validation;
pub mod cli;

// Re-export main types for convenience
pub use error::{ConversionError, Result};
pub use stats::ConversionStats;
pub use converter::MySQLToPostgreSQLConverter;
pub use cli::Cli;

#[cfg(test)]
mod tests;