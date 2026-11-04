//! Xref sections: the objects of each revision of the PDF.

use crate::obj::Obj;
use crate::{GenNum, ObjNum};
use std::collections::HashMap;

/// An object and generation number.
type Key = (ObjNum, GenNum);

/// Why the open section can't be written as an xref table.
pub enum XrefError {
    /// The section has two generations of the same object number.
    DuplicateObject {
        obj_num: ObjNum,
        gen_num1: GenNum,
        gen_num2: GenNum,
    },
    /// An object only referenced in the section would get a free entry, while another
    /// generation of the same object number is declared.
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
    // stream lengths of each section, measured in the previous pass
    measured: Vec<HashMap<Key, usize>>,
}

impl Default for Sections {
    fn default() -> Self {
        Self::new()
    }
}

impl Sections {
    /// One empty, open section.
    pub fn new() -> Self {
        Self {
            sections: vec![HashMap::new()],
            xref_offsets: vec![],
            measured: vec![],
        }
    }

    /// Starts the sections over for the next pass, keeping the stream lengths measured so far.
    pub fn restart(&mut self) {
        self.measured = self
            .sections
            .iter()
            .map(|section| {
                section
                    .iter()
                    .filter_map(|(key, obj)| Some((*key, obj.stream_len?)))
                    .collect()
            })
            .collect();
        self.sections = vec![HashMap::new()];
        self.xref_offsets.clear();
    }

    /// Every object in every section, including all declarations of a redeclared object.
    pub fn all(&self) -> impl Iterator<Item = &Obj> {
        self.sections.iter().flat_map(|section| section.values())
    }

    /// The most recent entry of `key`, declared or only referenced.
    pub fn find(&self, key: Key) -> Option<&Obj> {
        self.sections
            .iter()
            .rev()
            .find_map(|section| section.get(&key))
    }

    /// The open section.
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
        self.all().map(|obj| obj.obj_num).max().unwrap_or(0)
    }

    /// The offset of the most recent declaration of `key`.
    pub fn declared_offset(&self, key: Key) -> Option<usize> {
        self.sections
            .iter()
            .rev()
            .filter_map(|section| section.get(&key))
            .find_map(|obj| obj.offset)
    }

    /// Whether `key` was declared or referenced by an alias in any section.
    pub fn is_aliased(&self, key: Key) -> bool {
        self.sections
            .iter()
            .any(|section| section.get(&key).is_some_and(|obj| obj.alias.is_some()))
    }

    /// The length of the stream of `key` in the open section, measured in this pass if the
    /// stream has already ended, otherwise in the previous pass.
    pub fn stream_len(&self, key: Key) -> Option<usize> {
        self.current()
            .get(&key)
            .and_then(|obj| obj.stream_len)
            .or_else(|| self.measured.get(self.index())?.get(&key).copied())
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

#[cfg(test)]
mod tests {
    use super::{Sections, XrefError};
    use crate::obj::Obj;

    fn obj(obj_num: usize, gen_num: usize, offset: Option<usize>, alias: Option<&str>) -> Obj {
        Obj {
            obj_num,
            gen_num,
            offset,
            alias: alias.map(|alias| alias.parse().unwrap()),
            stream_len: None,
        }
    }

    fn insert(sections: &mut Sections, obj: Obj) {
        sections
            .current_mut()
            .insert((obj.obj_num, obj.gen_num), obj);
    }

    fn entries(sections: &Sections) -> Vec<(usize, usize, Option<usize>)> {
        match sections.xref_entries() {
            Ok(entries) => entries
                .iter()
                .map(|obj| (obj.obj_num, obj.gen_num, obj.offset))
                .collect(),
            Err(_) => panic!("unexpected xref error"),
        }
    }

    #[test]
    fn xref_offsets() {
        let mut sections = Sections::new();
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
        let mut sections = Sections::new();
        insert(&mut sections, obj(1, 0, Some(5), Some("a")));
        insert(&mut sections, obj(4, 0, None, None));
        sections.close(50);
        insert(&mut sections, obj(1, 0, None, Some("a")));
        insert(&mut sections, obj(2, 0, Some(60), None));

        assert_eq!(sections.max_obj_num(), 4);
        assert_eq!(sections.all().count(), 4);
        // the most recent entry, even if it isn't declared
        assert_eq!(sections.find((1, 0)).unwrap().offset, None);
        // the most recent declaration
        assert_eq!(sections.declared_offset((1, 0)), Some(5));
        assert_eq!(sections.declared_offset((4, 0)), None);
        assert_eq!(sections.declared_offset((9, 0)), None);
        assert!(sections.is_aliased((1, 0)));
        assert!(!sections.is_aliased((2, 0)));
        assert!(Sections::new().max_obj_num() == 0);
    }

    #[test]
    fn xref_entries() {
        let mut sections = Sections::new();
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
    fn xref_errors() {
        let mut sections = Sections::new();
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

        let mut sections = Sections::new();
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
        let mut sections = Sections::new();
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
        assert_eq!(sections.stream_len((1, 0)), Some(8));

        sections.restart();
        assert_eq!((sections.index(), sections.xref_offset()), (0, None));
        assert!(sections.current().is_empty());
        // measured in the previous pass, per section
        assert_eq!(sections.stream_len((1, 0)), Some(3));
        sections.close(10);
        assert_eq!(sections.stream_len((1, 0)), Some(8));
        assert_eq!(sections.stream_len((2, 0)), None);
        // measured in this pass takes precedence
        insert(
            &mut sections,
            Obj {
                stream_len: Some(9),
                ..obj(1, 0, Some(20), None)
            },
        );
        assert_eq!(sections.stream_len((1, 0)), Some(9));
        // a new pass from scratch forgets the measured lengths
        assert_eq!(Sections::new().stream_len((1, 0)), None);
    }
}
