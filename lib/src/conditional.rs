#[derive(Clone, Debug)]
pub struct Conditional {
    pub name: String,
    pub value: Option<String>,
    pub on: bool,
}
