//! Xref sections: the objects of each revision of the PDF.

use crate::obj::{Obj, ObjId};
use crate::{GenNum, ObjNum};
use std::collections::HashMap;
use std::iter;
use thiserror::Error;

/// Why the open section can't be written as an xref table.
#[derive(Debug, Error)]
pub enum XrefError {
    /// The section has two generations of the same object number.
    #[error("Object {obj_num} has generations {gen_num1} and {gen_num2} in one xref section")]
    DuplicateObject {
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    },
    /// An object only referenced in the section would get a free entry, while another
    /// generation of the same object number is declared.
    #[error(
        "Object {obj_num} {gen_num1} is referenced but not declared, while generation {gen_num2} is in use"
    )]
    UndeclaredGeneration {
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    },
}

/// Objects declared or first referenced in each xref section, and the offsets of the xref
/// tables closing them.
#[derive(Default)]
pub struct XRefSections {
    /// The sections closed by an xref table.
    closed: Vec<HashMap<ObjId, Obj>>,
    /// The section not closed yet.
    open: HashMap<ObjId, Obj>,
    xref_offsets: Vec<usize>,
    // stream lengths of each section, measured in the previous pass
    measured: Vec<HashMap<ObjId, usize>>,
    /// The free object numbers as listed by the closed sections, the head first.
    free_list: Vec<ObjNum>,
}

impl XRefSections {
    /// One empty, open section.
    pub fn new() -> Self {
        Self::default()
    }

    /// The sections, the open one last.
    fn sections(&self) -> impl DoubleEndedIterator<Item = &HashMap<ObjId, Obj>> {
        self.closed.iter().chain(iter::once(&self.open))
    }

    /// Starts the sections over for the next pass, keeping the stream lengths measured so far.
    pub fn restart(&mut self) {
        self.measured = self
            .sections()
            .map(|section| {
                section
                    .iter()
                    .filter_map(|(id, obj)| Some((*id, obj.stream_len?)))
                    .collect()
            })
            .collect();
        self.closed.clear();
        self.open.clear();
        self.xref_offsets.clear();
        self.free_list.clear();
    }

    /// Every object in every section, including all declarations of a redeclared object.
    pub fn all(&self) -> impl Iterator<Item = &Obj> {
        self.sections().flat_map(|section| section.values())
    }

    /// The most recent entry of `id`, declared or only referenced.
    pub fn find(&self, id: ObjId) -> Option<&Obj> {
        self.sections().rev().find_map(|section| section.get(&id))
    }

    /// The open section.
    pub fn current(&self) -> &HashMap<ObjId, Obj> {
        &self.open
    }

    pub fn current_mut(&mut self) -> &mut HashMap<ObjId, Obj> {
        &mut self.open
    }

    /// The index of the open section, which is also the number of xref tables so far.
    pub fn index(&self) -> usize {
        self.xref_offsets.len()
    }

    /// The offset of the most recent xref table.
    pub fn xref_offset(&self) -> Option<usize> {
        self.xref_offsets.last().copied()
    }

    /// The offset of the xref table before the most recent one, for `/Prev`.
    pub fn prev_xref_offset(&self) -> Option<usize> {
        self.xref_offsets.iter().rev().nth(1).copied()
    }

    /// The highest object number so far, 0 if there is none.
    pub fn max_obj_num(&self) -> ObjNum {
        self.all().map(|obj| obj.id.obj_num).max().unwrap_or(0)
    }

    /// The offset of the most recent declaration of `id`.
    pub fn declared_offset(&self, id: ObjId) -> Option<usize> {
        self.sections()
            .rev()
            .filter_map(|section| section.get(&id))
            .find_map(|obj| obj.offset)
    }

    /// Whether `id` was declared or referenced by an alias in any section.
    pub fn is_aliased(&self, id: ObjId) -> bool {
        self.sections()
            .any(|section| section.get(&id).is_some_and(|obj| obj.alias.is_some()))
    }

    /// The length of the stream of `id` in the open section, measured in this pass if the
    /// stream has already ended, otherwise in the previous pass.
    pub fn stream_len(&self, id: ObjId) -> Option<usize> {
        self.current()
            .get(&id)
            .and_then(|obj| obj.stream_len)
            .or_else(|| self.measured.get(self.index())?.get(&id).copied())
    }

    /// The free list after the open section: its free entries by object number, followed by
    /// the part of the previous list after the last object number the open section lists again.
    pub fn free_list(&self) -> Vec<ObjNum> {
        let mut free_list = self
            .open
            .values()
            .filter(|obj| obj.is_free())
            .map(|obj| obj.id.obj_num)
            .collect::<Vec<_>>();
        free_list.sort_unstable();
        let kept = self
            .free_list
            .iter()
            .rposition(|&obj_num| self.open.keys().any(|id| id.obj_num == obj_num))
            .map_or(0, |index| index + 1);
        free_list.extend_from_slice(&self.free_list[kept..]);
        free_list
    }

    /// The entries of the xref table closing the open section, sorted by object number. Object
    /// 0, the head of the free list, is listed in the first table and whenever the free list
    /// changes.
    pub fn xref_entries(&self) -> Result<Vec<Obj>, XrefError> {
        let mut objects = self.current().values().cloned().collect::<Vec<Obj>>();
        objects.sort_by_key(|obj| obj.id);
        if let Some(pair) = objects
            .windows(2)
            .find(|pair| pair[0].id.obj_num == pair[1].id.obj_num)
        {
            return Err(XrefError::DuplicateObject {
                obj_num: pair[0].id.obj_num,
                gen_num1: pair[0].id.gen_num,
                gen_num2: pair[1].id.gen_num,
            });
        }
        let undeclared = objects
            .iter()
            .filter(|obj| obj.offset.is_none() && !obj.free)
            .find_map(|obj| {
                self.all()
                    .find(|other| {
                        other.id.obj_num == obj.id.obj_num
                            && other.id.gen_num != obj.id.gen_num
                            && other.offset.is_some()
                    })
                    .map(|other| (obj, other))
            });
        if let Some((obj, other)) = undeclared {
            return Err(XrefError::UndeclaredGeneration {
                obj_num: obj.id.obj_num,
                gen_num1: obj.id.gen_num,
                gen_num2: other.id.gen_num,
            });
        }
        if self.index() == 0 || self.free_list() != self.free_list {
            objects.insert(
                0,
                Obj {
                    id: ObjId::new(0, 65535),
                    offset: Some(0),
                    alias: None,
                    stream_len: None,
                    free: false,
                },
            );
        }
        Ok(objects)
    }

    /// Closes the open section with the xref table at `xref_offset` and opens the next one.
    pub fn close(&mut self, xref_offset: usize) {
        self.free_list = self.free_list();
        self.xref_offsets.push(xref_offset);
        self.closed.push(std::mem::take(&mut self.open));
    }
}

#[cfg(test)]
mod tests {
    use super::{XRefSections, XrefError};
    use crate::obj::{Obj, ObjId};

    fn obj(obj_num: usize, gen_num: u16, offset: Option<usize>, alias: Option<&str>) -> Obj {
        Obj {
            id: ObjId::new(obj_num, gen_num),
            offset,
            alias: alias.map(|alias| alias.parse().unwrap()),
            stream_len: None,
            free: false,
        }
    }

    fn insert(sections: &mut XRefSections, obj: Obj) {
        sections.current_mut().insert(obj.id, obj);
    }

    fn entries(sections: &XRefSections) -> Vec<(usize, u16, Option<usize>)> {
        sections
            .xref_entries()
            .expect("no xref error")
            .iter()
            .map(|obj| (obj.id.obj_num, obj.id.gen_num, obj.offset))
            .collect()
    }

    #[test]
    fn xref_offsets() {
        let mut sections = XRefSections::new();
        assert_eq!(sections.index(), 0);
        assert_eq!(sections.xref_offset(), None);
        assert_eq!(sections.prev_xref_offset(), None);
        sections.close(10);
        assert_eq!(
            (
                sections.index(),
                sections.xref_offset(),
                sections.prev_xref_offset()
            ),
            (1, Some(10), None)
        );
        sections.close(20);
        sections.close(30);
        assert_eq!(
            (
                sections.index(),
                sections.xref_offset(),
                sections.prev_xref_offset()
            ),
            (3, Some(30), Some(20))
        );
        assert!(sections.current().is_empty());
    }

    #[test]
    fn lookups() {
        let mut sections = XRefSections::new();
        insert(&mut sections, obj(1, 0, Some(5), Some("a")));
        insert(&mut sections, obj(4, 0, None, None));
        sections.close(50);
        insert(&mut sections, obj(1, 0, None, Some("a")));
        insert(&mut sections, obj(2, 0, Some(60), None));

        assert_eq!(sections.max_obj_num(), 4);
        assert_eq!(sections.all().count(), 4);
        // the most recent entry, even if it isn't declared
        assert_eq!(sections.find(ObjId::new(1, 0)).unwrap().offset, None);
        // the most recent declaration
        assert_eq!(sections.declared_offset(ObjId::new(1, 0)), Some(5));
        assert_eq!(sections.declared_offset(ObjId::new(4, 0)), None);
        assert_eq!(sections.declared_offset(ObjId::new(9, 0)), None);
        assert!(sections.is_aliased(ObjId::new(1, 0)));
        assert!(!sections.is_aliased(ObjId::new(2, 0)));
        assert_eq!(XRefSections::new().max_obj_num(), 0);
    }

    #[test]
    fn xref_entries() {
        let mut sections = XRefSections::new();
        insert(&mut sections, obj(3, 0, Some(30), None));
        insert(&mut sections, obj(1, 0, Some(10), None));
        insert(&mut sections, obj(2, 0, None, None));
        // the first section starts with object 0, the entries are sorted
        assert_eq!(
            entries(&sections),
            [
                (0, 65535, Some(0)),
                (1, 0, Some(10)),
                (2, 0, None),
                (3, 0, Some(30))
            ]
        );
        sections.close(40);
        assert_eq!(entries(&sections), []);
        insert(&mut sections, obj(3, 0, Some(50), None));
        assert_eq!(entries(&sections), [(3, 0, Some(50))]);
    }

    #[test]
    fn free_list() {
        let mut sections = XRefSections::new();
        insert(&mut sections, obj(4, 0, None, None));
        insert(&mut sections, obj(1, 0, None, None));
        insert(&mut sections, obj(3, 0, None, None));
        insert(&mut sections, obj(2, 0, Some(10), None));
        assert_eq!(sections.free_list(), [1, 3, 4]);
        sections.close(20);
        // unchanged, so object 0 isn't listed again
        insert(&mut sections, obj(5, 0, Some(30), None));
        assert_eq!(sections.free_list(), [1, 3, 4]);
        assert_eq!(entries(&sections), [(5, 0, Some(30))]);
        sections.close(40);
        // the new free entries come first, the old list is kept after the last reused number
        insert(&mut sections, obj(6, 0, None, None));
        insert(&mut sections, obj(3, 0, Some(50), None));
        assert_eq!(sections.free_list(), [6, 4]);
        assert_eq!(
            entries(&sections),
            [(0, 65535, Some(0)), (3, 0, Some(50)), (6, 0, None)]
        );
        sections.close(60);
        sections.restart();
        assert_eq!(sections.free_list(), Vec::<usize>::new());
    }

    #[test]
    fn xref_errors() {
        let mut sections = XRefSections::new();
        insert(&mut sections, obj(1, 0, Some(10), None));
        insert(&mut sections, obj(1, 2, Some(20), None));
        assert!(matches!(
            sections.xref_entries(),
            Err(XrefError::DuplicateObject {
                obj_num: 1,
                gen_num1: 0,
                gen_num2: 2
            })
        ));

        let mut sections = XRefSections::new();
        insert(&mut sections, obj(1, 0, Some(10), None));
        sections.close(20);
        insert(&mut sections, obj(1, 1, None, None));
        assert!(matches!(
            sections.xref_entries(),
            Err(XrefError::UndeclaredGeneration {
                obj_num: 1,
                gen_num1: 1,
                gen_num2: 0
            })
        ));
    }

    #[test]
    fn stream_lengths() {
        let mut sections = XRefSections::new();
        insert(
            &mut sections,
            Obj {
                stream_len: Some(3),
                ..obj(1, 0, Some(0), None)
            },
        );
        sections.close(10);
        insert(
            &mut sections,
            Obj {
                stream_len: Some(8),
                ..obj(1, 0, Some(20), None)
            },
        );
        insert(&mut sections, obj(2, 0, Some(30), None));
        assert_eq!(sections.stream_len(ObjId::new(1, 0)), Some(8));

        sections.restart();
        assert_eq!((sections.index(), sections.xref_offset()), (0, None));
        assert!(sections.current().is_empty());
        // measured in the previous pass, per section
        assert_eq!(sections.stream_len(ObjId::new(1, 0)), Some(3));
        sections.close(10);
        assert_eq!(sections.stream_len(ObjId::new(1, 0)), Some(8));
        assert_eq!(sections.stream_len(ObjId::new(2, 0)), None);
        // measured in this pass takes precedence
        insert(
            &mut sections,
            Obj {
                stream_len: Some(9),
                ..obj(1, 0, Some(20), None)
            },
        );
        assert_eq!(sections.stream_len(ObjId::new(1, 0)), Some(9));
        // a new pass from scratch forgets the measured lengths
        assert_eq!(XRefSections::new().stream_len(ObjId::new(1, 0)), None);
    }
}
