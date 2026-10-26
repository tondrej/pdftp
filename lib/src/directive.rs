#[derive(Clone, Debug)]
pub enum Directive {
    Else,
    EndIf,
    EndStream,
    Header,
    If { expression: String },
    Include { path: String },
    IncludeRaw { path: String },
    Object { alias: String },
    Reference { alias: String },
    StartXRef,
    StartXRefObj { alias: String },
    Stream,
    StreamLen,
    Trailer,
    TrailerSize,
    Var { name: String },
    XRef,
}

pub const ELSE: &str = "else";
pub const ENDIF: &str = "endif";
pub const ENDSTREAM: &str = "endstream";
pub const HEADER: &str = "header";
pub const IF: &str = "if";
pub const INCLUDE: &str = "include";
pub const INCLUDERAW: &str = "includeraw";
pub const OBJECT: &str = "object";
pub const REF: &str = "ref";
pub const STARTXREF: &str = "startxref";
pub const STARTXREFOBJ: &str = "startxrefobj";
pub const STREAM: &str = "stream";
pub const STREAMLEN: &str = "streamlen";
pub const TRAILER: &str = "trailer";
pub const TRAILERSIZE: &str = "trailersize";
pub const VAR: &str = "var";
pub const XREF: &str = "xref";

impl Directive {
    pub fn from_string(s: &str) -> Option<Directive> {
        let parts = s.split(' ').collect::<Vec<_>>();
        match parts.len() {
            1 => match parts[0] {
                ELSE => Some(Directive::Else),
                ENDIF => Some(Directive::EndIf),
                ENDSTREAM => Some(Directive::EndStream),
                HEADER => Some(Directive::Header),
                STARTXREF => Some(Directive::StartXRef),
                STREAM => Some(Directive::Stream),
                STREAMLEN => Some(Directive::StreamLen),
                TRAILER => Some(Directive::Trailer),
                TRAILERSIZE => Some(Directive::TrailerSize),
                XREF => Some(Directive::XRef),
                _ => None,
            },
            2 => match parts[0] {
                IF => Some(Directive::If {
                    expression: parts[1].to_string(),
                }),
                INCLUDE => Some(Directive::Include {
                    path: parts[1].to_string(),
                }),
                INCLUDERAW => Some(Directive::IncludeRaw {
                    path: parts[1].to_string(),
                }),
                OBJECT => Some(Directive::Object {
                    alias: parts[1].to_string(),
                }),
                REF => Some(Directive::Reference {
                    alias: parts[1].to_string(),
                }),
                STARTXREFOBJ => Some(Directive::StartXRefObj {
                    alias: parts[1].to_string(),
                }),
                VAR => Some(Directive::Var {
                    name: parts[1].to_string(),
                }),
                _ => None,
            },
            _ => None,
        }
    }
}
