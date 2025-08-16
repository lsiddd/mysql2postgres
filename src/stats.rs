/// Statistics collected during the conversion process
#[derive(Debug, Clone, Copy, Default)]
pub struct ConversionStats {
    /// Total number of lines processed from the input file
    pub lines_processed: usize,
    
    /// Number of CREATE TABLE statements converted
    pub tables_created: usize,
    
    /// Number of INSERT statements converted
    pub inserts_converted: usize,
    
    /// Number of warnings generated during conversion
    pub warnings: usize,
    
    /// Number of errors encountered during conversion
    pub errors: usize,
    
    /// Number of times fast-path optimizations were used
    pub fast_path_hits: usize,
    
    /// Whether PostgreSQL validation passed
    pub validation_passed: bool,
}

impl ConversionStats {
    /// Create a new stats instance with default values
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Add stats from another instance to this one
    pub fn add(&mut self, other: &ConversionStats) {
        self.lines_processed += other.lines_processed;
        self.tables_created += other.tables_created;
        self.inserts_converted += other.inserts_converted;
        self.warnings += other.warnings;
        self.errors += other.errors;
        self.fast_path_hits += other.fast_path_hits;
        // validation_passed is handled separately
    }
    
    /// Get the success rate as a percentage
    pub fn success_rate(&self) -> f64 {
        if self.lines_processed == 0 {
            return 100.0;
        }
        let successful = self.lines_processed - self.errors;
        (successful as f64 / self.lines_processed as f64) * 100.0
    }
    
    /// Get the fast path efficiency as a percentage
    pub fn fast_path_efficiency(&self) -> f64 {
        if self.lines_processed == 0 {
            return 0.0;
        }
        (self.fast_path_hits as f64 / self.lines_processed as f64) * 100.0
    }
}

impl std::fmt::Display for ConversionStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Stats {{ lines_processed: {}, tables_created: {}, inserts_converted: {}, warnings: {}, errors: {}, fast_path_hits: {}, validation_passed: {} }}",
            self.lines_processed, 
            self.tables_created, 
            self.inserts_converted, 
            self.warnings, 
            self.errors, 
            self.fast_path_hits, 
            self.validation_passed
        )
    }
}