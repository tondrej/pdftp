//! Reading templates byte by byte.

use std::io;
use std::io::{BufRead, BufReader, Read};

/// A buffered reader that returns one byte at a time and can look at the next one.
pub struct ByteReader<R> {
    inner: BufReader<R>,
}

impl<R: Read> ByteReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner: BufReader::new(inner),
        }
    }

    /// The next byte, without consuming it, or `None` at the end.
    pub fn peek_byte(&mut self) -> io::Result<Option<u8>> {
        Ok(self.inner.fill_buf()?.first().copied())
    }

    /// Consumes and returns the next byte, or `None` at the end.
    pub fn next_byte(&mut self) -> io::Result<Option<u8>> {
        let byte = self.peek_byte()?;
        if byte.is_some() {
            self.inner.consume(1);
        }
        Ok(byte)
    }
}
