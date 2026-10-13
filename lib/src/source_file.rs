#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub line: usize,
    pub column: usize,
}

impl SourceFile {
    pub fn new(path: &str) -> Self {
        SourceFile {
            path: path.to_string(),
            line: 0,
            column: 0,
        }
    }

    pub fn next_line(&mut self) {
        self.line += 1;
        self.column = 0;
    }
}
