use std::io;
use std::path::{Path, PathBuf};
use crate::error::Error;

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub line: usize,
    pub column: usize,
}

impl SourceFile {
    pub fn new(path: &str) -> Self {
        SourceFile {
            path: path.to_string(),
            line: 0,
            column: 0,
        }
    }

    pub fn next_column(&mut self) {
        self.column += 1;
    }

    pub fn next_line(&mut self) {
        self.line += 1;
        self.column = 0;
    }

    pub fn resolve_path(&self, path: &str) -> Result<String, Error> {
        // absolute
        if Path::is_absolute(path.as_ref()) {
            return Ok(path.to_string());
        }

        // relative to current filename
        let mut path_buf = {
            let mut path_buf = PathBuf::from(self.path.as_str());
            path_buf.pop();
            path_buf
        };
        path_buf.push(path);
        Ok(path_buf
            .canonicalize()?
            .to_str()
            .ok_or(Error::Io(io::Error::from(io::ErrorKind::InvalidFilename)))?
            .to_string())
    }
}
