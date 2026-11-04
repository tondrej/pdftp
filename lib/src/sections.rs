use crate::obj::Obj;
use crate::{GenNum, ObjNum};
use std::collections::HashMap;

type Key = (ObjNum, GenNum);

pub enum XrefError {
    DuplicateObject {
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    },
    UndeclaredGeneration {
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    },
}

/// Objects declared or first referenced in each xref section, and the offsets of the xref
/// tables closing them. The last section is still open.
pub struct Sections {
    sections: Vec<HashMap<Key, Obj>>,
    xref_offsets: Vec<usize>,
}

impl Default for Sections {
    fn default() -> Self {
        Self::new()
    }
}

impl Sections {
    pub fn new() -> Self {
        Self {
            sections: vec![HashMap::new()],
            xref_offsets: vec![],
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &Obj> {
        self.sections.iter().flat_map(|section| section.values())
    }

    pub fn find(&self, key: Key) -> Option<&Obj> {
        self.sections
            .iter()
            .rev()
            .find_map(|section| section.get(&key))
    }

    pub fn current(&self) -> &HashMap<Key, Obj> {
        self.sections.last().unwrap()
    }

    pub fn current_mut(&mut self) -> &mut HashMap<Key, Obj> {
        self.sections.last_mut().unwrap()
    }

    /// The index of the open section, which is also the number of xref tables so far.
    pub fn index(&self) -> usize {
        self.xref_offsets.len()
    }

    pub fn xref_offset(&self) -> Option<usize> {
        self.xref_offsets.last().copied()
    }

    pub fn prev_xref_offset(&self) -> Option<usize> {
        self.xref_offsets.iter().rev().nth(1).copied()
    }

    pub fn max_obj_num(&self) -> ObjNum {
        self.all().map(|obj| obj.obj_num).max().unwrap_or(0)
    }

    pub fn declared_offset(&self, key: Key) -> Option<usize> {
        self.sections
            .iter()
            .rev()
            .filter_map(|section| section.get(&key))
            .find_map(|obj| obj.offset)
    }

    pub fn is_aliased(&self, key: Key) -> bool {
        self.sections
            .iter()
            .any(|section| section.get(&key).is_some_and(|obj| obj.alias.is_some()))
    }

    pub fn stream_len(&self, index: usize, key: Key) -> Option<usize> {
        self.sections.get(index)?.get(&key)?.stream_len
    }

    /// The entries of the xref table closing the open section, sorted by object number.
    pub fn xref_entries(&self) -> Result<Vec<Obj>, XrefError> {
        let mut objects = self.current().values().cloned().collect::<Vec<Obj>>();
        objects.sort_by_key(|obj| (obj.obj_num, obj.gen_num));
        if let Some(pair) = objects
            .windows(2)
            .find(|pair| pair[0].obj_num == pair[1].obj_num)
        {
            return Err(XrefError::DuplicateObject {
                obj_num: pair[0].obj_num,
                gen_num1: pair[0].gen_num,
                gen_num2: pair[1].gen_num,
            });
        }
        let undeclared = objects
            .iter()
            .filter(|obj| obj.offset.is_none())
            .find_map(|obj| {
                self.all()
                    .find(|other| {
                        other.obj_num == obj.obj_num
                            && other.gen_num != obj.gen_num
                            && other.offset.is_some()
                    })
                    .map(|other| (obj, other))
            });
        if let Some((obj, other)) = undeclared {
            return Err(XrefError::UndeclaredGeneration {
                obj_num: obj.obj_num,
                gen_num1: obj.gen_num,
                gen_num2: other.gen_num,
            });
        }
        if self.index() == 0 {
            objects.insert(
                0,
                Obj {
                    obj_num: 0,
                    gen_num: 65535,
                    offset: Some(0),
                    alias: None,
                    stream_len: None,
                },
            );
        }
        Ok(objects)
    }

    /// Closes the open section with the xref table at `xref_offset` and opens the next one.
    pub fn close(&mut self, xref_offset: usize) {
        self.xref_offsets.push(xref_offset);
        self.sections.push(HashMap::new());
    }
}
