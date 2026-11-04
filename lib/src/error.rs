use crate::obj_handle::ObjHandle;
use crate::processor::Processor;
use crate::source_file::SourceFile;
use crate::state::StateEnum;
use crate::{GenNum, ObjNum};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("No source file")]
    NoSourceFile,
    #[error("{source_file}: Unexpected end of file")]
    EOF { source_file: SourceFile },
    #[error("Processing finished already")]
    Finished,
    #[error("{source_file}: Invalid state: {state:?}")]
    InvalidState {
        source_file: SourceFile,
        state: StateEnum,
    },
    #[error("{source_file}: Invalid directive: {directive:?}")]
    InvalidDirective {
        source_file: SourceFile,
        directive: String,
    },
    #[error("{source_file}: Invalid reference: {reference:?}")]
    InvalidReference {
        source_file: SourceFile,
        reference: String,
    },
    #[error("{source_file}: Alias not found: {alias:?}")]
    AliasNotFound {
        source_file: SourceFile,
        alias: String,
    },
    #[error("{source_file}: Object not found: {obj_num}, {gen_num}")]
    ObjectNotFound {
        source_file: SourceFile,
        obj_num: ObjNum,
        gen_num: GenNum,
    },
    #[error("{source_file}: Variable not found: {name:?}")]
    VariableNotFound {
        source_file: SourceFile,
        name: String,
    },
    #[error("{source_file}: Catalog not found")]
    CatalogNotFound { source_file: SourceFile },
    #[error(
        "{source_file}: Object {obj_num} has generations {gen_num1} and {gen_num2} in one xref section"
    )]
    DuplicateObject {
        source_file: SourceFile,
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    },
    #[error(
        "{source_file}: Object {obj_num} {gen_num1} is referenced but not declared, while generation {gen_num2} is in use"
    )]
    UndeclaredGeneration {
        source_file: SourceFile,
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    },
}

fn location(processor: &Processor) -> SourceFile {
    let mut source_file = processor.source_file.clone();
    if let StateEnum::Directive(_) = processor.state {
        (source_file.line, source_file.column) = processor.state_position;
    }
    source_file
}

impl Error {
    pub fn alias_not_found(processor: &Processor, alias: &str) -> Error {
        Error::AliasNotFound {
            source_file: location(processor),
            alias: alias.to_string(),
        }
    }

    pub fn catalog_not_found(processor: &Processor) -> Error {
        Error::CatalogNotFound {
            source_file: location(processor),
        }
    }

    pub fn duplicate_object(
        processor: &Processor,
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    ) -> Error {
        Error::DuplicateObject {
            source_file: location(processor),
            obj_num,
            gen_num1,
            gen_num2,
        }
    }

    pub fn eof(processor: &Processor) -> Error {
        Error::EOF {
            source_file: location(processor),
        }
    }

    pub fn handle_not_found(processor: &Processor, handle: &ObjHandle) -> Error {
        match handle {
            ObjHandle::Alias(alias) => Self::alias_not_found(processor, alias.as_str()),
            ObjHandle::Id(obj_num, gen_num) => {
                Self::object_not_found(processor, *obj_num, *gen_num)
            }
        }
    }

    pub fn invalid_directive(processor: &Processor) -> Error {
        Error::InvalidDirective {
            source_file: location(processor),
            directive: String::from_utf8_lossy(&processor.state_data).into_owned(),
        }
    }

    pub fn invalid_reference(processor: &Processor, reference: &str) -> Error {
        Error::InvalidReference {
            source_file: location(processor),
            reference: reference.to_string(),
        }
    }

    pub fn invalid_state(processor: &Processor) -> Error {
        Error::InvalidState {
            source_file: location(processor),
            state: processor.state.clone(),
        }
    }

    pub fn object_not_found(processor: &Processor, obj_num: ObjNum, gen_num: GenNum) -> Error {
        Error::ObjectNotFound {
            source_file: location(processor),
            obj_num,
            gen_num,
        }
    }

    pub fn undeclared_generation(
        processor: &Processor,
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    ) -> Error {
        Error::UndeclaredGeneration {
            source_file: location(processor),
            obj_num,
            gen_num1,
            gen_num2,
        }
    }

    pub fn variable_not_found(processor: &Processor, variable: &str) -> Error {
        Error::VariableNotFound {
            source_file: location(processor),
            name: variable.to_string(),
        }
    }
}
