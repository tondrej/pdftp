//! Errors while processing a template.

use crate::obj::ObjId;
use crate::obj_handle::ObjHandle;
use crate::processor::Processor;
use crate::sections::XrefError;
use crate::source_file::SourceFile;
use crate::state::State;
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
    /// The template ended in the middle of something: a `\` escape at the very end, or an
    /// `{{if}}` without its `{{endif}}`.
    #[error("{source_file}: Unexpected end of file")]
    Eof { source_file: SourceFile },
    /// A tag that can't be parsed or isn't allowed where it is, e.g. an unknown tag, a wrong
    /// number of arguments, `{{else}}` without `{{if}}`, `{{startxref}}` before its `{{xref}}`
    /// or a recursive `{{include}}`. `directive` is the text between `{{` and `}}`.
    #[error("{source_file}: Invalid directive: {directive:?}")]
    InvalidDirective {
        source_file: SourceFile,
        directive: String,
    },
    /// `{{startxrefobj alias}}` before the object with that alias is declared.
    #[error("{source_file}: Alias not found: {alias:?}")]
    AliasNotFound {
        source_file: SourceFile,
        alias: String,
    },
    /// `{{startxrefobj x y}}` before object `x y` is declared.
    #[error("{source_file}: Object not found: {}, {}", .obj_id.obj_num, .obj_id.gen_num)]
    ObjectNotFound {
        source_file: SourceFile,
        obj_id: ObjId,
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
    /// An `{{xref}}` can't list the objects of its section: two generations of one object
    /// number, or a free entry that would delete another generation of a declared object.
    #[error("{source_file}: {error}")]
    Xref {
        source_file: SourceFile,
        error: XrefError,
    },
}

/// The position for an error: the opening `{{` of the tag being processed, otherwise the current
/// position.
fn location(processor: &Processor) -> SourceFile {
    let mut source_file = processor.source_file().clone();
    if processor.state == State::Directive {
        source_file.position = processor.directive_position;
    }
    source_file
}

/// Constructors taking the position from the processor: the opening `{{` of the tag being
/// processed, otherwise the current position.
impl Error {
    /// Creates [`Error::AliasNotFound`].
    pub(crate) fn alias_not_found(processor: &Processor, alias: &str) -> Error {
        Error::AliasNotFound {
            source_file: location(processor),
            alias: alias.to_string(),
        }
    }

    /// Creates [`Error::CatalogNotFound`].
    pub(crate) fn catalog_not_found(processor: &Processor) -> Error {
        Error::CatalogNotFound {
            source_file: location(processor),
        }
    }

    /// Creates [`Error::Eof`].
    pub(crate) fn eof(processor: &Processor) -> Error {
        Error::Eof {
            source_file: location(processor),
        }
    }

    /// Creates [`Error::AliasNotFound`] or [`Error::ObjectNotFound`], depending on how the object
    /// is referred to.
    pub(crate) fn handle_not_found(processor: &Processor, handle: &ObjHandle) -> Error {
        match handle {
            ObjHandle::Alias(alias) => Self::alias_not_found(processor, alias.as_str()),
            ObjHandle::Id(obj_id) => Self::object_not_found(processor, *obj_id),
        }
    }

    /// Creates [`Error::InvalidDirective`] for the tag being processed.
    pub(crate) fn invalid_directive(processor: &Processor) -> Error {
        Error::InvalidDirective {
            source_file: location(processor),
            directive: String::from_utf8_lossy(&processor.directive_text).into_owned(),
        }
    }

    /// Creates [`Error::ObjectNotFound`].
    pub(crate) fn object_not_found(processor: &Processor, obj_id: ObjId) -> Error {
        Error::ObjectNotFound {
            source_file: location(processor),
            obj_id,
        }
    }

    /// Creates [`Error::Xref`].
    pub(crate) fn xref(processor: &Processor, error: XrefError) -> Error {
        Error::Xref {
            source_file: location(processor),
            error,
        }
    }

    /// Creates [`Error::VariableNotFound`].
    pub(crate) fn variable_not_found(processor: &Processor, variable: &str) -> Error {
        Error::VariableNotFound {
            source_file: location(processor),
            name: variable.to_string(),
        }
    }
}
