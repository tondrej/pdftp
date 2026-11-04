use crate::obj_handle::ObjHandle;
use crate::version::Version;
use std::path::PathBuf;
use std::str::FromStr;
use thiserror::Error;

#[derive(Clone, Debug)]
pub enum Directive {
    Def { name: String, value: Option<String> },
    Else,
    EndIf,
    EndStream,
    Header { version: Version },
    If { name: String, value: Option<String> },
    Include { path: PathBuf },
    IncludeRaw { path: PathBuf },
    Object { handle: ObjHandle },
    PrevXRef,
    Reference { handle: ObjHandle },
    StartXRef,
    StartXRefObj { handle: ObjHandle },
    Stream,
    StreamLen,
    Trailer,
    TrailerSize,
    Undef { name: String },
    Var { name: String },
    XRef,
}

pub const DEF: &str = "def";
pub const ELSE: &str = "else";
pub const ENDIF: &str = "endif";
pub const ENDSTREAM: &str = "endstream";
pub const HEADER: &str = "header";
pub const IF: &str = "if";
pub const INCLUDE: &str = "include";
pub const INCLUDERAW: &str = "includeraw";
pub const OBJECT: &str = "object";
pub const PREVXREF: &str = "prevxref";
pub const REF: &str = "ref";
pub const STARTXREF: &str = "startxref";
pub const STARTXREFOBJ: &str = "startxrefobj";
pub const STREAM: &str = "stream";
pub const STREAMLEN: &str = "streamlen";
pub const TRAILER: &str = "trailer";
pub const TRAILERSIZE: &str = "trailersize";
pub const UNDEF: &str = "undef";
pub const VAR: &str = "var";
pub const XREF: &str = "xref";

#[derive(Error, Debug)]
pub enum Error {
    #[error("Parsing error")]
    ParsingError,
}

fn split_words(s: &str) -> Result<Vec<String>, Error> {
    let mut words = vec![];
    let mut chars = s.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let mut word = String::new();
        match chars.next() {
            Some('"') => {
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => word.push(chars.next().ok_or(Error::ParsingError)?),
                        Some(c) => word.push(c),
                        None => return Err(Error::ParsingError),
                    }
                }
                if chars.peek().is_some_and(|c| !c.is_whitespace()) {
                    return Err(Error::ParsingError);
                }
            }
            Some(c) => {
                word.push(c);
                while let Some(c) = chars.next_if(|c| !c.is_whitespace()) {
                    if c == '"' {
                        return Err(Error::ParsingError);
                    }
                    word.push(c);
                }
            }
            None => return Ok(words),
        }
        words.push(word);
    }
}

impl FromStr for Directive {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let words = split_words(s)?;
        let parts = words.iter().map(String::as_str).collect::<Vec<_>>();
        match parts.len() {
            1 => match parts[0] {
                ELSE => Ok(Directive::Else),
                ENDIF => Ok(Directive::EndIf),
                ENDSTREAM => Ok(Directive::EndStream),
                HEADER => Ok(Directive::Header {
                    version: Version::default(),
                }),
                PREVXREF => Ok(Directive::PrevXRef),
                STARTXREF => Ok(Directive::StartXRef),
                STREAM => Ok(Directive::Stream),
                STREAMLEN => Ok(Directive::StreamLen),
                TRAILER => Ok(Directive::Trailer),
                TRAILERSIZE => Ok(Directive::TrailerSize),
                XREF => Ok(Directive::XRef),
                _ => Err(Error::ParsingError),
            },
            2 => match parts[0] {
                DEF => Ok(Directive::Def {
                    name: parts[1].to_string(),
                    value: None,
                }),
                HEADER if let Ok(version) = parts[1].parse() => Ok(Directive::Header { version }),
                IF => Ok(Directive::If {
                    name: parts[1].to_string(),
                    value: None,
                }),
                INCLUDE => Ok(Directive::Include {
                    path: PathBuf::from(parts[1]),
                }),
                INCLUDERAW => Ok(Directive::IncludeRaw {
                    path: PathBuf::from(parts[1]),
                }),
                OBJECT if let Ok(handle) = parts[1].parse() => Ok(Directive::Object { handle }),
                REF if let Ok(handle) = parts[1].parse() => Ok(Directive::Reference { handle }),
                STARTXREFOBJ if let Ok(handle) = parts[1].parse() => {
                    Ok(Directive::StartXRefObj { handle })
                }
                UNDEF => Ok(Directive::Undef {
                    name: parts[1].to_string(),
                }),
                VAR => Ok(Directive::Var {
                    name: parts[1].to_string(),
                }),
                _ => Err(Error::ParsingError),
            },
            3 => match parts[0] {
                DEF => Ok(Directive::Def {
                    name: parts[1].to_string(),
                    value: Some(parts[2].to_string()),
                }),
                IF => Ok(Directive::If {
                    name: parts[1].to_string(),
                    value: Some(parts[2].to_string()),
                }),
                OBJECT if let Ok(handle) = format!("{} {}", parts[1], parts[2]).parse() => {
                    Ok(Directive::Object { handle })
                }
                REF if let Ok(handle) = format!("{} {}", parts[1], parts[2]).parse() => {
                    Ok(Directive::Reference { handle })
                }
                STARTXREFOBJ if let Ok(handle) = format!("{} {}", parts[1], parts[2]).parse() => {
                    Ok(Directive::StartXRefObj { handle })
                }
                _ => Err(Error::ParsingError),
            },
            _ => Err(Error::ParsingError),
        }
    }
}
