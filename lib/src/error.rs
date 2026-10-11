use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("Unexpected end of file")]
    EOF,
    #[error("Processing finished already")]
    Finished,
    #[error("Invalid directive: {0}")]
    InvalidDirective(String),
}
