#[derive(Clone)]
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

impl Directive {
    pub fn from_string(s: &str) -> Option<Directive> {
        let parts = s.split(' ').collect::<Vec<_>>();
        match parts.len() {
            1 => match parts[0] {
                "else" => Some(Directive::Else),
                "endif" => Some(Directive::EndIf),
                "endstream" => Some(Directive::EndStream),
                "header" => Some(Directive::Header),
                "startxref" => Some(Directive::StartXRef),
                "stream" => Some(Directive::Stream),
                "streamlen" => Some(Directive::StreamLen),
                "trailer" => Some(Directive::Trailer),
                "trailersize" => Some(Directive::TrailerSize),
                "xref" => Some(Directive::XRef),
                _ => None,
            },
            2 => match parts[0] {
                "if" => Some(Directive::If {
                    expression: parts[1].to_string(),
                }),
                "include" => Some(Directive::Include {
                    path: parts[1].to_string(),
                }),
                "includeraw" => Some(Directive::IncludeRaw {
                    path: parts[1].to_string(),
                }),
                "object" => Some(Directive::Object {
                    alias: parts[1].to_string(),
                }),
                "ref" => Some(Directive::Reference {
                    alias: parts[1].to_string(),
                }),
                "startxrefobj" => Some(Directive::StartXRefObj {
                    alias: parts[1].to_string(),
                }),
                "var" => Some(Directive::Var {
                    name: parts[1].to_string(),
                }),
                _ => None,
            },
            _ => None,
        }
    }
}
