use crate::source_file::SourceFile;
use crate::state::StateEnum;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("No source file")]
    NoSourceFile,
    #[error("{source_file:?} Unexpected end of file")]
    EOF { source_file: SourceFile },
    #[error("Processing finished already")]
    Finished,
    #[error("{source_file:?} Invalid state: {state:?}")]
    InvalidState {
        source_file: SourceFile,
        state: StateEnum,
    },
    #[error("{source_file:?} Invalid directive: {eol:?}")]
    InvalidEol {
        source_file: SourceFile,
        eol: String,
    },
    #[error("{source_file:?} Invalid directive: {directive:?}")]
    InvalidDirective {
        source_file: SourceFile,
        directive: String,
    },
    #[error("{source_file:?} Invalid reference: {reference:?}")]
    InvalidReference {
        source_file: SourceFile,
        reference: String,
    },
    #[error("{source_file:?} Alias not found: {alias:?}")]
    AliasNotFound {
        source_file: SourceFile,
        alias: String,
    },
    #[error("{source_file:?} Variable not found: {name:?}")]
    VariableNotFound {
        source_file: SourceFile,
        name: String,
    },
    #[error("Catalog not found")]
    CatalogNotFound,
}
