//! Template files and positions in them.

use crate::error::Error;
use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

/// A line and column in a template, both starting at 1. A UTF-8 character counts as one
/// column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    /// Line 1, column 1.
    pub const START: Position = Position { line: 1, column: 1 };

    pub fn next_column(&mut self) {
        self.column += 1;
    }

    pub fn next_line(&mut self) {
        self.line += 1;
        self.column = 1;
    }
}

/// Formats as `line:column`.
impl Display for Position {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// A template file and a position in it.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// The canonical path.
    pub path: PathBuf,
    pub position: Position,
}

/// Formats as `path:line:column`.
impl Display for SourceFile {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.path.display(), self.position)
    }
}

impl SourceFile {
    /// The start of the file at `path`, which must exist.
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, Error> {
        Ok(SourceFile {
            path: path.as_ref().canonicalize()?,
            position: Position::START,
        })
    }

    /// Resolves `path` relative to the directory of this file, as `{{include}}` paths are. An
    /// absolute `path` is used as it is.
    pub fn resolve_path(&self, path: &Path) -> Result<PathBuf, Error> {
        let directory = self.path.parent().unwrap_or(Path::new(""));
        Ok(directory.join(path).canonicalize()?)
    }
}
