use crate::processor::Processor;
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

impl Error {
    pub fn alias_not_found(processor: &Processor, alias: &str) -> Error {
        Error::AliasNotFound {
            source_file: processor.source_file.clone(),
            alias: alias.to_string(),
        }
    }

    pub fn eof(processor: &Processor) -> Error {
        Error::EOF {
            source_file: processor.source_file.clone(),
        }
    }

    pub fn invalid_directive(processor: &Processor) -> Error {
        Error::InvalidDirective {
            source_file: processor.source_file.clone(),
            directive: processor.state_data.clone(),
        }
    }

    pub fn invalid_eol(processor: &Processor, eol: &str) -> Error {
        Error::InvalidEol {
            source_file: processor.source_file.clone(),
            eol: eol.to_string(),
        }
    }

    pub fn invalid_reference(processor: &Processor, reference: &str) -> Error {
        Error::InvalidReference {
            source_file: processor.source_file.clone(),
            reference: reference.to_string(),
        }
    }

    pub fn invalid_state(processor: &Processor) -> Error {
        Error::InvalidState {
            source_file: processor.source_file.clone(),
            state: processor.state.clone(),
        }
    }

    pub fn variable_not_found(processor: &Processor, variable: &str) -> Error {
        Error::VariableNotFound {
            source_file: processor.source_file.clone(),
            name: variable.to_string(),
        }
    }
}
