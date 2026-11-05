//! Parsing tags, the text between `{{` and `}}`.

use crate::obj_handle::ObjHandle;
use crate::version::Version;
use std::path::PathBuf;
use std::str::FromStr;
use thiserror::Error;

#[derive(Clone, Debug)]
/// A parsed tag.
pub enum Directive {
    /// `{{def name [value]}}`
    Def { name: String, value: Option<String> },
    /// `{{else}}`
    Else,
    /// `{{endif}}`
    EndIf,
    /// `{{endstream}}`
    EndStream,
    /// `{{header [version]}}`
    Header { version: Version },
    /// `{{if name [value]}}`
    If { name: String, value: Option<String> },
    /// `{{include path}}`
    Include { path: PathBuf },
    /// `{{includeraw path}}`
    IncludeRaw { path: PathBuf },
    /// `{{object alias}}` or `{{object x y}}`
    Object { handle: ObjHandle },
    /// `{{prevxref}}`
    PrevXRef,
    /// `{{ref alias}}` or `{{ref x y}}`
    Reference { handle: ObjHandle },
    /// `{{startxref}}`
    StartXRef,
    /// `{{startxrefobj alias}}` or `{{startxrefobj x y}}`
    StartXRefObj { handle: ObjHandle },
    /// `{{stream}}`
    Stream,
    /// `{{streamlen}}`
    StreamLen,
    /// `{{trailer}}`
    Trailer,
    /// `{{trailersize}}`
    TrailerSize,
    /// `{{undef name}}`
    Undef { name: String },
    /// `{{var name}}`
    Var { name: String },
    /// `{{xref}}`
    XRef,
}

// tag names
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
/// The tag can't be parsed.
pub enum Error {
    #[error("Parsing error")]
    ParsingError,
}

/// Splits a tag into words separated by whitespace. A word starting with `"` runs to the
/// closing quote and may contain whitespace; inside it, `\x` stands for `x`.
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
        let words = words.iter().map(String::as_str).collect::<Vec<_>>();
        let handle = |words: &[&str]| ObjHandle::from_words(words).map_err(|_| Error::ParsingError);
        Ok(match words.as_slice() {
            [DEF, name] => Directive::Def {
                name: name.to_string(),
                value: None,
            },
            [DEF, name, value] => Directive::Def {
                name: name.to_string(),
                value: Some(value.to_string()),
            },
            [ELSE] => Directive::Else,
            [ENDIF] => Directive::EndIf,
            [ENDSTREAM] => Directive::EndStream,
            [HEADER] => Directive::Header {
                version: Version::default(),
            },
            [HEADER, version] => Directive::Header {
                version: version.parse().map_err(|_| Error::ParsingError)?,
            },
            [IF, name] => Directive::If {
                name: name.to_string(),
                value: None,
            },
            [IF, name, value] => Directive::If {
                name: name.to_string(),
                value: Some(value.to_string()),
            },
            [INCLUDE, path] => Directive::Include {
                path: PathBuf::from(path),
            },
            [INCLUDERAW, path] => Directive::IncludeRaw {
                path: PathBuf::from(path),
            },
            [OBJECT, words @ ..] => Directive::Object {
                handle: handle(words)?,
            },
            [PREVXREF] => Directive::PrevXRef,
            [REF, words @ ..] => Directive::Reference {
                handle: handle(words)?,
            },
            [STARTXREF] => Directive::StartXRef,
            [STARTXREFOBJ, words @ ..] => Directive::StartXRefObj {
                handle: handle(words)?,
            },
            [STREAM] => Directive::Stream,
            [STREAMLEN] => Directive::StreamLen,
            [TRAILER] => Directive::Trailer,
            [TRAILERSIZE] => Directive::TrailerSize,
            [UNDEF, name] => Directive::Undef {
                name: name.to_string(),
            },
            [VAR, name] => Directive::Var {
                name: name.to_string(),
            },
            [XREF] => Directive::XRef,
            _ => return Err(Error::ParsingError),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Directive, split_words};
    use crate::obj::ObjId;
    use crate::obj_handle::ObjHandle;

    #[test]
    fn words() {
        for (s, words) in [
            ("", vec![]),
            ("  \t ", vec![]),
            ("ref a", vec!["ref", "a"]),
            (" \tdef\t x  1 ", vec!["def", "x", "1"]),
            (r#"def x "a b""#, vec!["def", "x", "a b"]),
            (r#"def x """#, vec!["def", "x", ""]),
            (r#"def x "a\"b\\c\d""#, vec!["def", "x", r#"a"b\cd"#]),
            (r#""a b" c"#, vec!["a b", "c"]),
            (r"include a\b.in", vec!["include", r"a\b.in"]),
        ] {
            assert_eq!(split_words(s).unwrap(), words, "{s:?}");
        }
        for s in [
            r#"def x "abc"#,
            r#"def x "a"b"#,
            r#"def x a"b"#,
            r#"def x "a\"#,
        ] {
            assert!(split_words(s).is_err(), "{s:?}");
        }
    }

    fn parse(s: &str) -> Directive {
        s.parse().unwrap_or_else(|_| panic!("{s:?}"))
    }

    #[test]
    fn tags() {
        assert!(matches!(parse("else"), Directive::Else));
        assert!(matches!(parse("endif"), Directive::EndIf));
        assert!(matches!(parse("stream"), Directive::Stream));
        assert!(matches!(parse("endstream"), Directive::EndStream));
        assert!(matches!(parse("streamlen"), Directive::StreamLen));
        assert!(matches!(parse("xref"), Directive::XRef));
        assert!(matches!(parse("prevxref"), Directive::PrevXRef));
        assert!(matches!(parse("startxref"), Directive::StartXRef));
        assert!(matches!(parse("trailer"), Directive::Trailer));
        assert!(matches!(parse("trailersize"), Directive::TrailerSize));
        assert!(
            matches!(parse("header"), Directive::Header { version } if version.major == 1 && version.minor == 7)
        );
        assert!(
            matches!(parse("header 2.0"), Directive::Header { version } if version.major == 2 && version.minor == 0)
        );
        assert!(matches!(parse("def x"), Directive::Def { name, value: None } if name == "x"));
        assert!(
            matches!(parse("def x 1"), Directive::Def { name, value: Some(v) } if name == "x" && v == "1")
        );
        assert!(matches!(parse("if x"), Directive::If { name, value: None } if name == "x"));
        assert!(
            matches!(parse(r#"if x "a b""#), Directive::If { value: Some(v), .. } if v == "a b")
        );
        assert!(matches!(parse("undef x"), Directive::Undef { name } if name == "x"));
        assert!(matches!(parse("var x"), Directive::Var { name } if name == "x"));
        assert!(
            matches!(parse(r#"include "a b.in""#), Directive::Include { path } if path.to_str() == Some("a b.in"))
        );
        assert!(
            matches!(parse("includeraw a.dat"), Directive::IncludeRaw { path } if path.to_str() == Some("a.dat"))
        );
        assert!(
            matches!(parse("object a"), Directive::Object { handle: ObjHandle::Alias(a) } if a.as_str() == "a")
        );
        assert!(matches!(
            parse("object 3 1"),
            Directive::Object {
                handle: ObjHandle::Id(ObjId {
                    obj_num: 3,
                    gen_num: 1
                })
            }
        ));
        assert!(matches!(
            parse("ref 3 0"),
            Directive::Reference {
                handle: ObjHandle::Id(ObjId {
                    obj_num: 3,
                    gen_num: 0
                })
            }
        ));
        assert!(matches!(
            parse("startxrefobj a"),
            Directive::StartXRefObj {
                handle: ObjHandle::Alias(_)
            }
        ));
    }

    #[test]
    fn invalid_tags() {
        for s in [
            "",
            "bogus",
            "else x",
            "xref 1",
            "header 1",
            "header 1.7 x",
            "def",
            "def x 1 2",
            "if",
            "if x 1 2",
            "undef",
            "undef x y",
            "var",
            "include",
            "include a b",
            "object",
            "object 5",
            "object 0 0",
            "object 1 2 3",
            "ref",
            "ref 1 x",
            "startxrefobj",
            "streamlen 1",
        ] {
            assert!(s.parse::<Directive>().is_err(), "{s:?}");
        }
    }
}
