//! PDF objects.

use crate::alias::Alias;
use crate::{GenNum, ObjNum};

#[derive(Debug, Clone)]
/// An object declared by `{{object}}`, or only referenced so far.
pub struct Obj {
    pub obj_num: ObjNum,
    pub gen_num: GenNum,
    /// The output offset of its `x y obj`, `None` if it is only referenced.
    pub offset: Option<usize>,
    /// The alias it was declared or referenced by, if any.
    pub alias: Option<Alias>,
    /// The length of its stream, once the stream has ended.
    pub stream_len: Option<usize>,
}
