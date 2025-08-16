use clap::Parser;
use std::path::PathBuf;

/// Command-line interface for mysql2postgres
#[derive(Parser)]
#[command(name = "mysql2postgres")]
#[command(about = "Convert MySQL dump files to PostgreSQL format")]
#[command(version = "0.1.0")]
pub struct Cli {
    /// Path to MySQL dump file (use '-' for stdin)
    pub input_file: String,

    /// Path to output PostgreSQL dump file (optional when using --stdout)
    pub output_file: Option<PathBuf>,

    /// Chunk size for reading large files
    #[arg(long, default_value_t = 8192)]
    pub chunk_size: usize,

    /// Run test suite
    #[arg(long)]
    pub test: bool,

    /// Enable verbose logging
    #[arg(short, long)]
    pub verbose: bool,
    
    /// Skip PostgreSQL output validation
    #[arg(long)]
    pub no_validation: bool,

    /// Output the converted SQL directly to stdout
    #[arg(long)]
    pub stdout: bool,

    /// Remove MySQL-specific comments from output (INDEX, KEY definitions)
    #[arg(long)]
    pub remove_mysql_comments: bool,
}

impl Cli {
    /// Parse command line arguments
    pub fn parse_args() -> Self {
        let cli = Self::parse();
        
        // Validate that either output_file is provided or stdout is enabled
        if cli.output_file.is_none() && !cli.stdout {
            eprintln!("Error: Must specify either an output file or use --stdout");
            std::process::exit(1);
        }
        
        cli
    }
    
    /// Check if output should go to stdout
    pub fn use_stdout(&self) -> bool {
        self.stdout
    }
    
    /// Check if input should come from stdin
    pub fn use_stdin(&self) -> bool {
        self.input_file == "-"
    }
    
    /// Get the output file path if specified
    pub fn output_file(&self) -> Option<&PathBuf> {
        self.output_file.as_ref()
    }
    
    /// Check if validation is enabled
    pub fn validation_enabled(&self) -> bool {
        !self.no_validation
    }

    /// Check if MySQL comments should be removed
    pub fn should_remove_mysql_comments(&self) -> bool {
        self.remove_mysql_comments
    }
}