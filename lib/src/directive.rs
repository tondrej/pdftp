#[derive(Clone)]
pub enum Directive {
    Else,
    EndIf,
    Header,
    If,
    Include { path: String },
    IncludeRaw { path: String },
    Object { alias: String },
    Reference { alias: String },
    StartXRef,
    StartXRefObj { obj_num: usize, gen_num: usize },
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
                "header" => Some(Directive::Header),
                "startxref" => Some(Directive::StartXRef),
                "streamlen" => Some(Directive::StreamLen),
                "trailer" => Some(Directive::Trailer),
                "xref" => Some(Directive::XRef),
                _ => None,
            },
            2 => match parts[0] {
                "include" => Some(Directive::Include {
                    path: parts[1].to_string(),
                }),
                "object" => Some(Directive::Object {
                    alias: parts[1].to_string(),
                }),
                "ref" => Some(Directive::Reference {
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
