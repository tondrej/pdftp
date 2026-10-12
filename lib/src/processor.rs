use crate::directive::Directive;
use crate::error::Error;
use crate::source_file::SourceFile;
use crate::state::StateEnum;
use char_reader::CharReader;
use std::fs::File;
use std::io::{BufReader, Read};

pub struct Processor<R: Read> {
    reader: CharReader<R>,
    pub(crate) state_data: String,
    pub(crate) state: StateEnum,
    pub source_files: Vec<SourceFile>,
}

impl<R: Read> Processor<R> {
    pub fn new(reader: CharReader<R>, path: &str) -> Self {
        Self {
            reader,
            state: StateEnum::new(),
            state_data: String::with_capacity(255),
            source_files: vec![SourceFile::new(path)],
        }
    }

    pub fn peek_char(&mut self) -> Result<Option<char>, Error> {
        Ok(self.reader.peek_char()?)
    }

    pub fn peek_char_is(&mut self, c: char) -> Result<bool, Error> {
        match self.peek_char()? {
            Some(p) if p == c => Ok(true),
            _ => Ok(false),
        }
    }

    pub fn next_char_is(&mut self, c: char) -> Result<bool, Error> {
        let peek = self.peek_char_is(c)?;
        if peek {
            self.next_char()?;
        }
        Ok(peek)
    }

    pub fn next_line(&mut self) {
        if let Some(source_file) = self.source_files.last_mut() {
            source_file.next_line();
        }
    }

    pub fn inc_column(&mut self) {
        if let Some(source_file) = self.source_files.last_mut() {
            source_file.column += 1;
        }
    }

    pub fn inc_offset(&mut self, offset: usize) {
        if let Some(source_file) = self.source_files.last_mut() {
            source_file.offset += offset;
        }
    }

    pub fn next_char(&mut self) -> Result<Option<char>, Error> {
        match self.reader.next_char()? {
            Some(c) => {
                self.inc_offset(c.len_utf8());
                match c {
                    '\n' => self.next_line(),
                    '\r' if self.peek_char_is('\n')? => {
                        self.reader.next_char()?;
                        self.next_line();
                    }
                    _ => self.inc_column(),
                }
                Ok(Some(c))
            }
            None => Ok(None),
        }
    }

    pub fn process_directive(&mut self, directive: Directive) -> Result<(), Error> {
        if let StateEnum::Directive(state) = &self.state {
            match directive {
                Directive::Header => {}
                Directive::Include { .. } => {}
                Directive::Object { .. } => {}
                Directive::Reference { .. } => {}
                Directive::StartXRef => {}
                Directive::StreamLen => {}
                Directive::Trailer => {}
                Directive::Var { .. } => {}
                Directive::XRef => {}
                Directive::Else => {}
                Directive::If => {}
                Directive::IncludeRaw { .. } => {}
                Directive::StartXRefObj { .. } => {}
                Directive::TrailerSize => {}
            }
            self.state_data.clear();
            self.state = state.end_directive();
        }
        Ok(())
    }

    pub fn process_all(&mut self) -> Result<(), Error> {
        loop {
            self.state = self.state.clone().advance(self)?;
            if let StateEnum::Finished(_) = self.state {
                break;
            }
        }
        Ok(())
    }
}

impl Processor<BufReader<File>> {
    pub fn create(input_filename: &str) -> Result<Processor<BufReader<File>>, Error> {
        Ok(Processor::new(
            CharReader::new(BufReader::new(File::open(input_filename)?)),
            input_filename,
        ))
    }
}
