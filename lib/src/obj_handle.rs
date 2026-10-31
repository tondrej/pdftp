use crate::{GenNum, ObjNum};
use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Clone)]
pub enum ObjHandle {
    Alias(String),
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
        let parts = s.split(' ').filter(|&p| !p.is_empty()).collect::<Vec<_>>();
        match parts.len() {
            1 => Ok(ObjHandle::Alias(parts[0].to_string())),
            2 if let Ok(obj_num) = parts[0].parse::<ObjNum>()
                && let Ok(gen_num) = parts[1].parse::<GenNum>() =>
            {
                Ok(ObjHandle::Id(obj_num, gen_num))
            }
            _ => Err(Error::ParsingError),
        }
    }
}
