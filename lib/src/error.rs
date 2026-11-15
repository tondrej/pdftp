//! Errors while processing a template.

use crate::obj::ObjId;
use crate::obj_handle::ObjHandle;
use crate::processor::Processor;
use crate::source_file::SourceFileInfo;
use crate::xref_sections::XrefError;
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
    #[error("{file_info}: Unexpected end of file")]
    Eof { file_info: SourceFileInfo },
    /// A tag that can't be parsed or isn't allowed where it is, e.g. an unknown tag, a wrong
    /// number of arguments, `{{else}}` without `{{if}}`, `{{startxref}}` before its `{{xref}}`
    /// or a recursive `{{include}}`. `directive` is the text between `{{` and `}}`.
    #[error("{file_info}: Invalid directive: {directive:?}")]
    InvalidDirective {
        file_info: SourceFileInfo,
        directive: String,
    },
    /// `{{startxrefobj alias}}` before the object with that alias is declared.
    #[error("{file_info}: Alias not found: {alias:?}")]
    AliasNotFound {
        file_info: SourceFileInfo,
        alias: String,
    },
    /// `{{startxrefobj x y}}` before object `x y` is declared.
    #[error("{file_info}: Object not found: {}, {}", .obj_id.obj_num, .obj_id.gen_num)]
    ObjectNotFound {
        file_info: SourceFileInfo,
        obj_id: ObjId,
    },
    /// `{{var name}}` of a variable that isn't defined.
    #[error("{file_info}: Variable not found: {name:?}")]
    VariableNotFound {
        file_info: SourceFileInfo,
        name: String,
    },
    /// `{{trailer}}` without an object with the alias `catalog`.
    #[error("{file_info}: Catalog not found")]
    CatalogNotFound { file_info: SourceFileInfo },
    /// An `{{xref}}` can't list the objects of its section: two generations of one object
    /// number, or a free entry that would delete another generation of a declared object.
    #[error("{file_info}: {error}")]
    Xref {
        file_info: SourceFileInfo,
        error: XrefError,
    },
}

/// Constructors taking the position from the processor: the opening `{{` of the tag being
/// processed, otherwise the current position.
impl Error {
    /// Creates [`Error::AliasNotFound`].
    pub(crate) fn alias_not_found(processor: &Processor, alias: &str) -> Self {
        Self::AliasNotFound {
            file_info: processor.location(),
            alias: alias.to_string(),
        }
    }

    /// Creates [`Error::CatalogNotFound`].
    pub(crate) fn catalog_not_found(processor: &Processor) -> Self {
        Self::CatalogNotFound {
            file_info: processor.location(),
        }
    }

    /// Creates [`Error::Eof`].
    pub(crate) fn eof(processor: &Processor) -> Self {
        Self::Eof {
            file_info: processor.location(),
        }
    }

    /// Creates [`Error::AliasNotFound`] or [`Error::ObjectNotFound`], depending on how the object
    /// is referred to.
    pub(crate) fn handle_not_found(processor: &Processor, handle: &ObjHandle) -> Self {
        match handle {
            ObjHandle::Alias(alias) => Self::alias_not_found(processor, alias.as_str()),
            ObjHandle::Id(obj_id) => Self::object_not_found(processor, *obj_id),
        }
    }

    /// Creates [`Error::InvalidDirective`] for the tag being processed.
    pub(crate) fn invalid_directive(processor: &Processor) -> Self {
        Self::InvalidDirective {
            file_info: processor.location(),
            directive: processor.directive_text(),
        }
    }

    /// Creates [`Error::ObjectNotFound`].
    pub(crate) fn object_not_found(processor: &Processor, obj_id: ObjId) -> Self {
        Self::ObjectNotFound {
            file_info: processor.location(),
            obj_id,
        }
    }

    /// Creates [`Error::Xref`].
    pub(crate) fn xref(processor: &Processor, error: XrefError) -> Self {
        Self::Xref {
            file_info: processor.location(),
            error,
        }
    }

    /// Creates [`Error::VariableNotFound`].
    pub(crate) fn variable_not_found(processor: &Processor, variable: &str) -> Self {
        Self::VariableNotFound {
            file_info: processor.location(),
            name: variable.to_string(),
        }
    }
}
