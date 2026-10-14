#[derive(Debug, Clone)]
pub struct Obj {
    pub obj_num: usize,
    pub gen_num: usize,
    pub offset: Option<usize>,
    pub alias: String,
}

impl Obj {
    pub fn new(obj_num: usize, gen_num: usize, offset: Option<usize>, alias: String) -> Self {
        Self { obj_num, gen_num, offset, alias, }
    }
}