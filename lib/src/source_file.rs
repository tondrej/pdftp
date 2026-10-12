#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}

impl SourceFile {
    pub fn new(path: &str) -> Self {
        SourceFile {
            path: path.to_string(),
            offset: 0,
            line: 0,
            column: 0,
        }
    }

    pub fn next_line(&mut self) {
        self.line += 1;
        self.column = 0;
    }
}
