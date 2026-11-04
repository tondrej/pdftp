//! Errors while processing a template.

use crate::obj_handle::ObjHandle;
use crate::processor::Processor;
use crate::source_file::SourceFile;
use crate::state::StateEnum;
use crate::{GenNum, ObjNum};
use thiserror::Error;

/// An error while processing a template.
///
/// Most variants carry the position in the template, shown as `path:line:column` at the start
/// of the message. For an error caused by a tag, the position is that of its opening `{{`.
#[derive(Error, Debug)]
pub enum Error {
    /// Reading the template or an included file, or writing the output, failed. This includes
    /// a missing input file and an output file that is the input file
    /// ([`std::io::ErrorKind::AlreadyExists`]).
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Not currently raised.
    #[error("No source file")]
    NoSourceFile,
    /// The template ended in the middle of something: a `\` escape at the very end, or an
    /// `{{if}}` without its `{{endif}}`.
    #[error("{source_file}: Unexpected end of file")]
    EOF { source_file: SourceFile },
    /// The state machine was advanced after it finished. Indicates a bug.
    #[error("Processing finished already")]
    Finished,
    /// A tag was processed outside of the tag state. Indicates a bug.
    #[error("{source_file}: Invalid state: {state:?}")]
    InvalidState {
        source_file: SourceFile,
        state: StateEnum,
    },
    /// A tag that can't be parsed or isn't allowed where it is, e.g. an unknown tag, a wrong
    /// number of arguments, `{{else}}` without `{{if}}`, `{{startxref}}` before its `{{xref}}`
    /// or a recursive `{{include}}`. `directive` is the text between `{{` and `}}`.
    #[error("{source_file}: Invalid directive: {directive:?}")]
    InvalidDirective {
        source_file: SourceFile,
        directive: String,
    },
    /// Not currently raised.
    #[error("{source_file}: Invalid reference: {reference:?}")]
    InvalidReference {
        source_file: SourceFile,
        reference: String,
    },
    /// `{{startxrefobj alias}}` before the object with that alias is declared.
    #[error("{source_file}: Alias not found: {alias:?}")]
    AliasNotFound {
        source_file: SourceFile,
        alias: String,
    },
    /// `{{startxrefobj x y}}` before object `x y` is declared.
    #[error("{source_file}: Object not found: {obj_num}, {gen_num}")]
    ObjectNotFound {
        source_file: SourceFile,
        obj_num: ObjNum,
        gen_num: GenNum,
    },
    /// `{{var name}}` of a variable that isn't defined.
    #[error("{source_file}: Variable not found: {name:?}")]
    VariableNotFound {
        source_file: SourceFile,
        name: String,
    },
    /// `{{trailer}}` without an object with the alias `catalog`.
    #[error("{source_file}: Catalog not found")]
    CatalogNotFound { source_file: SourceFile },
    /// An xref section would list two generations of the same object number.
    #[error(
        "{source_file}: Object {obj_num} has generations {gen_num1} and {gen_num2} in one xref section"
    )]
    DuplicateObject {
        source_file: SourceFile,
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    },
    /// An xref section would list object `obj_num gen_num1`, which is only referenced, as free,
    /// while generation `gen_num2` of the same object number is declared. The free entry would
    /// delete that object.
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

/// The position for an error: the opening `{{` of the tag being processed, otherwise the current
/// position.
fn location(processor: &Processor) -> SourceFile {
    let mut source_file = processor.source_file.clone();
    if let StateEnum::Directive(_) = processor.state {
        (source_file.line, source_file.column) = processor.state_position;
    }
    source_file
}

/// Constructors taking the position from the processor: the opening `{{` of the tag being
/// processed, otherwise the current position.
impl Error {
    /// Creates [`Error::AliasNotFound`].
    pub fn alias_not_found(processor: &Processor, alias: &str) -> Error {
        Error::AliasNotFound {
            source_file: location(processor),
            alias: alias.to_string(),
        }
    }

    /// Creates [`Error::CatalogNotFound`].
    pub fn catalog_not_found(processor: &Processor) -> Error {
        Error::CatalogNotFound {
            source_file: location(processor),
        }
    }

    /// Creates [`Error::DuplicateObject`].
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

    /// Creates [`Error::EOF`].
    pub fn eof(processor: &Processor) -> Error {
        Error::EOF {
            source_file: location(processor),
        }
    }

    /// Creates [`Error::AliasNotFound`] or [`Error::ObjectNotFound`], depending on how the object
    /// is referred to.
    pub fn handle_not_found(processor: &Processor, handle: &ObjHandle) -> Error {
        match handle {
            ObjHandle::Alias(alias) => Self::alias_not_found(processor, alias.as_str()),
            ObjHandle::Id(obj_num, gen_num) => {
                Self::object_not_found(processor, *obj_num, *gen_num)
            }
        }
    }

    /// Creates [`Error::InvalidDirective`] for the tag being processed.
    pub fn invalid_directive(processor: &Processor) -> Error {
        Error::InvalidDirective {
            source_file: location(processor),
            directive: String::from_utf8_lossy(&processor.state_data).into_owned(),
        }
    }

    /// Creates [`Error::InvalidReference`].
    pub fn invalid_reference(processor: &Processor, reference: &str) -> Error {
        Error::InvalidReference {
            source_file: location(processor),
            reference: reference.to_string(),
        }
    }

    /// Creates [`Error::InvalidState`].
    pub fn invalid_state(processor: &Processor) -> Error {
        Error::InvalidState {
            source_file: location(processor),
            state: processor.state.clone(),
        }
    }

    /// Creates [`Error::ObjectNotFound`].
    pub fn object_not_found(processor: &Processor, obj_num: ObjNum, gen_num: GenNum) -> Error {
        Error::ObjectNotFound {
            source_file: location(processor),
            obj_num,
            gen_num,
        }
    }

    /// Creates [`Error::UndeclaredGeneration`].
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

    /// Creates [`Error::VariableNotFound`].
    pub fn variable_not_found(processor: &Processor, variable: &str) -> Error {
        Error::VariableNotFound {
            source_file: location(processor),
            name: variable.to_string(),
        }
    }
}
