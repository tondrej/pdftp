//! `{{if}}` blocks.

/// An open `{{if}}`.
#[derive(Clone, Debug)]
struct Conditional {
    /// Whether the condition matched when the `{{if}}` was processed.
    matches: bool,
    /// `true` before the `{{else}}`, `false` after it. The branch is taken when this equals
    /// `matches`.
    on: bool,
}

/// The open `{{if}}` tags, innermost last.
#[derive(Clone, Debug)]
pub struct Conditionals {
    open: Vec<Conditional>,
    /// Whether every open `{{if}}` is in its taken branch.
    active: bool,
}

impl Default for Conditionals {
    fn default() -> Self {
        Self {
            open: vec![],
            active: true,
        }
    }
}

impl Conditionals {
    /// Opens an `{{if}}` whose condition `matches`.
    pub fn open(&mut self, matches: bool) {
        self.open.push(Conditional { matches, on: true });
        self.update();
    }

    /// Switches the innermost `{{if}}` to its `{{else}}` branch. Returns `false` if there is no
    /// open `{{if}}`, or it is in its `{{else}}` branch already.
    #[must_use]
    pub fn else_branch(&mut self) -> bool {
        match self.open.last_mut() {
            Some(conditional) if conditional.on => conditional.on = false,
            _ => return false,
        }
        self.update();
        true
    }

    /// Closes the innermost `{{if}}`. Returns `false` if there is none.
    #[must_use]
    pub fn close(&mut self) -> bool {
        if self.open.pop().is_none() {
            return false;
        }
        self.update();
        true
    }

    /// Whether output is written, i.e. every open `{{if}}` is in its taken branch.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Whether no `{{if}}` is open.
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    fn update(&mut self) {
        self.active = self.open.iter().all(|c| c.matches == c.on);
    }
}
