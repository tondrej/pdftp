//! The error of the parsers for tags and their parts.

use std::num::ParseIntError;
use thiserror::Error;

/// A tag, alias, object handle or version that can't be parsed.
#[derive(Debug, Error)]
#[error("parse error")]
pub struct ParseError;

impl From<ParseIntError> for ParseError {
    fn from(_: ParseIntError) -> Self {
        ParseError
    }
}
