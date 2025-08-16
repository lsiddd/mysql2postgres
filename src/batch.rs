use crate::stats::ConversionStats;

/// Optimized batch processing with pre-categorized lines
pub struct LineBatch {
    pub lines: Vec<(usize, String, LineType)>, // (line_number, content, type)
    pub stats: ConversionStats,
}

/// Classification of SQL line types for optimized processing
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineType {
    /// CREATE TABLE statement
    CreateTable,
    /// INSERT statement
    Insert,
    /// Line that should be skipped
    Skip,
    /// Regular SQL line
    Regular,
    /// Empty line
    Empty,
}

impl LineBatch {
    /// Create a new batch with the specified capacity
    pub fn new(capacity: usize) -> Self {
        Self {
            lines: Vec::with_capacity(capacity),
            stats: ConversionStats::default(),
        }
    }

    /// Check if the batch is full
    pub fn is_full(&self, max_size: usize) -> bool {
        self.lines.len() >= max_size
    }

    /// Add a line to the batch
    pub fn add_line(&mut self, line_number: usize, line: String, line_type: LineType) {
        self.lines.push((line_number, line, line_type));
    }

    /// Clear the batch for reuse
    pub fn clear(&mut self) {
        self.lines.clear();
        self.stats = ConversionStats::default();
    }
    
    /// Get the number of lines in the batch
    pub fn len(&self) -> usize {
        self.lines.len()
    }
    
    /// Check if the batch is empty
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}