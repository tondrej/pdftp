use thiserror::Error;
use crate::state::{StateEnum};

#[derive(Error, Debug)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("Unexpected end of file")]
    EOF,
    #[error("Processing finished already")]
    Finished,
    #[error("Invalid state: {0}")]
    InvalidState(StateEnum),
    #[error("Invalid directive: {0}")]
    InvalidDirective(String),
}
