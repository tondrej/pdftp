use crate::alias::Alias;
use crate::{GenNum, ObjNum};
use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Clone)]
pub enum ObjHandle {
    Alias(Alias),
    Id(ObjNum, GenNum),
}

#[derive(Error, Debug)]
pub enum Error {
    #[error("Parsing error")]
    ParsingError,
}

impl FromStr for ObjHandle {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parts = s.split_whitespace().collect::<Vec<_>>();
        match parts.len() {
            1 => Ok(ObjHandle::Alias(
                parts[0].parse().map_err(|_| Error::ParsingError)?,
            )),
            2 if let Ok(obj_num) = parts[0].parse::<ObjNum>()
                && let Ok(gen_num) = parts[1].parse::<GenNum>()
                && obj_num > 0
                && gen_num <= 65535 =>
            {
                Ok(ObjHandle::Id(obj_num, gen_num))
            }
            _ => Err(Error::ParsingError),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ObjHandle;

    #[test]
    fn parse() {
        assert!(
            matches!("pages".parse(), Ok(ObjHandle::Alias(alias)) if alias.as_str() == "pages")
        );
        assert!(matches!("1 0".parse(), Ok(ObjHandle::Id(1, 0))));
        assert!(matches!(" 12\t3 ".parse(), Ok(ObjHandle::Id(12, 3))));
        assert!(matches!("1 65535".parse(), Ok(ObjHandle::Id(1, 65535))));
        for s in ["", "5", "0 0", "1 65536", "1 -1", "a 0", "1 a", "1 0 0"] {
            assert!(s.parse::<ObjHandle>().is_err(), "{s:?}");
        }
    }
}
