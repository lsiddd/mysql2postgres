use mysql2postgres::{Cli, MySQLToPostgreSQLConverter};
use log::LevelFilter;
use std::process;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse_args();

    // Initialize logger
    let log_level = if cli.verbose {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };
    
    env_logger::Builder::from_default_env()
        .filter_level(log_level)
        .init();

    if cli.test {
        println!("Running tests...");
        // Tests are run via `cargo test`
        println!("Please run `cargo test` to execute the test suite");
        return Ok(());
    }

    // Run conversion
    let converter = if cli.use_stdout() {
        MySQLToPostgreSQLConverter::new_with_stdout(
            &cli.input_file,
            cli.chunk_size,
            cli.should_remove_mysql_comments(),
        )?
        .with_validation(cli.validation_enabled())
    } else {
        MySQLToPostgreSQLConverter::new(
            &cli.input_file,
            cli.output_file().unwrap().clone(),
            cli.chunk_size,
            cli.should_remove_mysql_comments(),
        )?
        .with_validation(cli.validation_enabled())
    };

    match converter.convert() {
        Ok(stats) => {
            eprintln!("\nConversion completed successfully!");
            eprintln!("Lines processed: {}", stats.lines_processed);
            eprintln!("Tables created: {}", stats.tables_created);
            eprintln!("Insert statements converted: {}", stats.inserts_converted);
            eprintln!("Fast path optimizations: {}", stats.fast_path_hits);
            eprintln!("Warnings: {}", stats.warnings);
            eprintln!("Errors: {}", stats.errors);
            eprintln!("PostgreSQL validation: {}", if stats.validation_passed { "PASSED" } else { "FAILED/SKIPPED" });
            if !cli.use_stdout() {
                eprintln!("Output written to: {}", cli.output_file().unwrap().display());
            } else if cli.use_stdin() {
                eprintln!("Converted from stdin to stdout");
            }
        }
        Err(e) => {
            eprintln!("Conversion failed: {}", e);
            process::exit(1);
        }
    }

    Ok(())
}