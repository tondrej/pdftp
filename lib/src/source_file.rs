use crate::error::Error;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
}

impl SourceFile {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, Error> {
        Ok(SourceFile {
            path: PathBuf::from(path.as_ref()).canonicalize()?,
            line: 0,
            column: 0,
        })
    }

    pub fn next_column(&mut self) {
        self.column += 1;
    }

    pub fn next_line(&mut self) {
        self.line += 1;
        self.column = 0;
    }

    pub fn resolve_path<P: AsRef<Path>>(&self, path: P) -> Result<PathBuf, Error> {
        if path.as_ref().is_absolute() {
            return Ok(PathBuf::from(path.as_ref()));
        }

        // relative to current filename's directory
        let mut result = self.path.clone();
        result.pop();
        result.push(path);

        Ok(result.canonicalize()?)
    }
}
