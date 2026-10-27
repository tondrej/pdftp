use std::str::FromStr;
use thiserror::Error;
use crate::{GenNum, ObjNum};

#[derive(Debug, Clone)]
pub struct Obj {
    pub obj_num: ObjNum,
    pub gen_num: GenNum,
    pub offset: Option<usize>,
    pub alias: Option<String>,
    pub stream_offset: Option<usize>,
    pub stream_len: Option<usize>,
}

#[derive(Debug)]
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
        let parts = s.split(' ').collect::<Vec<_>>();
        match parts.len() {
            1 => Ok(ObjHandle::Alias(parts[0].to_string())),
            2 if let (Ok(obj_num), Ok(gen_num)) =
                (parts[0].parse::<usize>(), parts[1].parse::<usize>()) =>
                {
                    Ok(ObjHandle::Id(obj_num, gen_num))
                }
            _ => Err(Error::ParsingError),
        }
    }
}