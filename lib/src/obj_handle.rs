//! Object references in tags.

use crate::alias::Alias;
use crate::obj::ObjId;
use crate::{GenNum, ObjNum};
use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Clone)]
/// How a tag refers to an object.
pub enum ObjHandle {
    /// By alias, e.g. `catalog`.
    Alias(Alias),
    /// By object and generation number, e.g. `1 0`. The object number is at least 1, the
    /// generation at most 65535.
    Id(ObjId),
}

#[derive(Error, Debug)]
/// The text is neither a valid alias nor a valid object and generation number.
pub enum Error {
    #[error("Parsing error")]
    ParsingError,
}

impl ObjHandle {
    /// Parses the words of a handle: one word is an alias, two are an object and generation
    /// number.
    pub fn from_words(words: &[&str]) -> Result<Self, Error> {
        match words {
            [alias] => Ok(ObjHandle::Alias(
                alias.parse().map_err(|_| Error::ParsingError)?,
            )),
            [obj_num, gen_num]
                if let Ok(obj_num) = obj_num.parse::<ObjNum>()
                    && let Ok(gen_num) = gen_num.parse::<GenNum>()
                    && obj_num > 0
                    && gen_num <= 65535 =>
            {
                Ok(ObjHandle::Id(ObjId::new(obj_num, gen_num)))
            }
            _ => Err(Error::ParsingError),
        }
    }
}

impl FromStr for ObjHandle {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_words(&s.split_whitespace().collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::ObjHandle;
    use crate::obj::ObjId;

    #[test]
    fn parse() {
        assert!(
            matches!("pages".parse(), Ok(ObjHandle::Alias(alias)) if alias.as_str() == "pages")
        );
        assert!(matches!(
            "1 0".parse(),
            Ok(ObjHandle::Id(ObjId {
                obj_num: 1,
                gen_num: 0
            }))
        ));
        assert!(matches!(
            " 12\t3 ".parse(),
            Ok(ObjHandle::Id(ObjId {
                obj_num: 12,
                gen_num: 3
            }))
        ));
        assert!(matches!(
            "1 65535".parse(),
            Ok(ObjHandle::Id(ObjId {
                obj_num: 1,
                gen_num: 65535
            }))
        ));
        for s in ["", "5", "0 0", "1 65536", "1 -1", "a 0", "1 a", "1 0 0"] {
            assert!(s.parse::<ObjHandle>().is_err(), "{s:?}");
        }
    }
}
