use crate::source_file::SourceFile;
use crate::state::StateEnum;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{source_file:?} Unexpected end of file")]
    EOF { source_file: SourceFile },
    #[error("Processing finished already")]
    Finished,
    #[error("{source_file:?} Invalid state: {state:?}")]
    InvalidState {
        source_file: SourceFile,
        state: StateEnum,
    },
    #[error("{source_file:?} Invalid directive: {directive:?}")]
    InvalidDirective {
        source_file: SourceFile,
        directive: String,
    },
}
