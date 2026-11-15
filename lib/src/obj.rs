//! PDF objects.

use crate::alias::Alias;
use crate::{GenNum, ObjNum};
use std::fmt::{Display, Formatter};

/// An object number and generation number, ordered by number, then generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjId {
    pub obj_num: ObjNum,
    pub gen_num: GenNum,
}

impl ObjId {
    pub fn new(obj_num: ObjNum, gen_num: GenNum) -> Self {
        Self { obj_num, gen_num }
    }
}

/// Formats as `obj_num gen_num`, e.g. `1 0`.
impl Display for ObjId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.obj_num, self.gen_num)
    }
}

/// An object declared by `{{object}}`, freed by `{{freeobject}}`, or only referenced so far.
#[derive(Debug, Clone)]
pub struct Obj {
    pub id: ObjId,
    /// The output offset of its `x y obj`, `None` if it is only referenced or freed.
    pub offset: Option<usize>,
    /// The alias it was declared or referenced by, if any.
    pub alias: Option<Alias>,
    /// The length of its stream, once the stream has ended.
    pub stream_len: Option<usize>,
    /// Whether `{{freeobject}}` freed it in this section.
    pub free: bool,
}

impl Obj {
    /// Whether it gets a free entry in the xref table: freed, or only referenced.
    #[must_use]
    pub fn is_free(&self) -> bool {
        self.free || self.offset.is_none()
    }
}
