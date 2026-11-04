//! `{{if}}` blocks.

#[derive(Clone, Debug)]
/// An open `{{if}}`.
pub struct Conditional {
    /// Whether the condition matched when the `{{if}}` was processed.
    pub matches: bool,
    /// `true` before the `{{else}}`, `false` after it. The branch is taken when this equals
    /// `matches`.
    pub on: bool,
}
