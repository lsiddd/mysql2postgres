use std::fs::File;
use std::io::{BufRead, BufReader, StdinLock};
use bstr::ByteSlice;

/// High-performance streaming reader with larger buffers for optimal I/O
pub enum OptimizedStreamReader {
    File {
        reader: BufReader<File>,
        #[allow(dead_code)]
        buffer: Vec<u8>,
        #[allow(dead_code)]
        line_buffer: String,
    },
    Stdin {
        reader: BufReader<StdinLock<'static>>,
        #[allow(dead_code)]
        buffer: Vec<u8>,
        #[allow(dead_code)]
        line_buffer: String,
    },
}

impl OptimizedStreamReader {
    /// Create a new optimized stream reader for file input
    pub fn new(file: File) -> Self {
        Self::File {
            reader: BufReader::with_capacity(1024 * 1024, file), // 1MB buffer
            buffer: Vec::with_capacity(8192),
            line_buffer: String::with_capacity(1024),
        }
    }
    
    /// Create a new optimized stream reader for stdin input
    pub fn new_stdin() -> Self {
        let stdin = Box::leak(Box::new(std::io::stdin()));
        Self::Stdin {
            reader: BufReader::with_capacity(1024 * 1024, stdin.lock()), // 1MB buffer
            buffer: Vec::with_capacity(8192),
            line_buffer: String::with_capacity(1024),
        }
    }
    
    /// Create an iterator over lines
    pub fn lines(self) -> Box<dyn Iterator<Item = Result<String, std::io::Error>>> {
        match self {
            Self::File { reader, .. } => {
                Box::new(reader.split(b'\n').map(|line_result| {
                    match line_result {
                        Ok(line_bytes) => {
                            // Use bstr for efficient UTF-8 handling
                            if line_bytes.is_utf8() {
                                let line = std::str::from_utf8(&line_bytes).unwrap();
                                Ok(line.trim_end_matches('\r').to_string())
                            } else {
                                // Fallback for non-UTF8 content
                                let line = String::from_utf8_lossy(&line_bytes);
                                Ok(line.trim_end_matches('\r').to_string())
                            }
                        }
                        Err(e) => Err(e),
                    }
                }))
            }
            Self::Stdin { reader, .. } => {
                Box::new(reader.split(b'\n').map(|line_result| {
                    match line_result {
                        Ok(line_bytes) => {
                            // Use bstr for efficient UTF-8 handling
                            if line_bytes.is_utf8() {
                                let line = std::str::from_utf8(&line_bytes).unwrap();
                                Ok(line.trim_end_matches('\r').to_string())
                            } else {
                                // Fallback for non-UTF8 content
                                let line = String::from_utf8_lossy(&line_bytes);
                                Ok(line.trim_end_matches('\r').to_string())
                            }
                        }
                        Err(e) => Err(e),
                    }
                }))
            }
        }
    }
}