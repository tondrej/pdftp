use crate::alias::Alias;
use crate::{GenNum, ObjNum};

#[derive(Debug, Clone)]
pub struct Obj {
    pub obj_num: ObjNum,
    pub gen_num: GenNum,
    pub offset: Option<usize>,
    pub alias: Option<Alias>,
    pub stream_offset: Option<usize>,
    pub stream_len: Option<usize>,
}
