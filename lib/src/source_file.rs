//! Template files and positions in them.

use crate::byte_reader::ByteReader;
use crate::error::Error;
use std::fmt::{Display, Formatter};
use std::fs::File;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

macro_rules! position_number {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(NonZeroUsize);

        impl $name {
            pub const MIN: Self = Self(NonZeroUsize::MIN);

            #[must_use]
            pub const fn get(self) -> usize {
                self.0.get()
            }

            #[must_use]
            pub fn checked_add(self, rhs: usize) -> Option<Self> {
                self.0.checked_add(rhs).map(Self)
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                Display::fmt(&self.0, f)
            }
        }

        impl From<$name> for usize {
            fn from(value: $name) -> Self {
                value.0.get()
            }
        }

        impl TryFrom<usize> for $name {
            type Error = std::num::TryFromIntError;

            fn try_from(value: usize) -> Result<Self, Self::Error> {
                NonZeroUsize::try_from(value).map(Self)
            }
        }

        impl PartialEq<usize> for $name {
            fn eq(&self, other: &usize) -> bool {
                self.0.get() == *other
            }
        }

        impl PartialEq<$name> for usize {
            fn eq(&self, other: &$name) -> bool {
                *self == other.0.get()
            }
        }
    };
}

position_number!(
    /// A 1-based line number in a template.
    LineNo
);
position_number!(
    /// A 1-based column number in a template. A UTF-8 character counts as one column.
    ColumnNo
);

/// A line and column in a template, both starting at 1. A UTF-8 character counts as one
/// column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: LineNo,
    pub column: ColumnNo,
}

impl Position {
    /// Line 1, column 1.
    pub const START: Self = Self {
        line: LineNo::MIN,
        column: ColumnNo::MIN,
    };

    pub fn next_column(&mut self) {
        self.column = self.column.checked_add(1).expect("Column number overflow");
    }

    pub fn next_line(&mut self) {
        self.line = self.line.checked_add(1).expect("Line number overflow");
        self.column = ColumnNo::MIN;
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
pub struct SourceFileInfo {
    /// The canonical path.
    pub path: PathBuf,
    pub position: Position,
}

/// Formats as `path:line:column`.
impl Display for SourceFileInfo {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.path.display(), self.position)
    }
}

impl SourceFileInfo {
    /// The start of the file at `path`, which must exist.
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, Error> {
        Ok(Self {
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

/// A file being processed.
pub(crate) struct SourceFile {
    pub(crate) reader: ByteReader<File>,
    /// The position in the file.
    pub(crate) info: SourceFileInfo,
}

impl SourceFile {
    /// Opens the file at `path`, at its start.
    pub(crate) fn open<P: AsRef<Path>>(path: P) -> Result<Self, Error> {
        let info = SourceFileInfo::new(path)?;
        Ok(Self {
            reader: ByteReader::new(File::open(&info.path)?),
            info,
        })
    }
}
