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

/// An `{{else}}` or `{{endif}}` without a matching `{{if}}`.
#[derive(Debug)]
pub struct Unmatched;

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

    /// Switches the innermost `{{if}}` to its `{{else}}` branch. Fails if there is no open
    /// `{{if}}`, or it is in its `{{else}}` branch already.
    pub fn else_branch(&mut self) -> Result<(), Unmatched> {
        match self.open.last_mut() {
            Some(conditional) if conditional.on => conditional.on = false,
            _ => return Err(Unmatched),
        }
        self.update();
        Ok(())
    }

    /// Closes the innermost `{{if}}`. Fails if there is none.
    pub fn close(&mut self) -> Result<(), Unmatched> {
        self.open.pop().ok_or(Unmatched)?;
        self.update();
        Ok(())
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
