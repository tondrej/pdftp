use crate::directive::Directive;
use crate::error::Error;
use crate::source_file::SourceFile;
use crate::state::StateEnum;
use char_reader::CharReader;
use std::fs::File;
use std::io::{BufReader, Read, Write};

pub const HEADER: &[u8] = b"%PDF-1.7\n%\xa0\xf2\xa4\xf4";

enum Pass {
    ReadInput,
    WriteOutput,
}

pub struct Processor<R: Read, W: Write> {
    reader: CharReader<R>,
    writer: W,
    pass: Pass,
    pub(crate) state_data: String,
    pub(crate) state: StateEnum,
    pub source_files: Vec<SourceFile>,
    pub dst_offset: usize,
}

impl<R: Read, W: Write> Processor<R, W> {
    pub fn new(reader: CharReader<R>, path: &str, writer: W) -> Self {
        Self {
            reader,
            writer,
            pass: Pass::ReadInput,
            state: StateEnum::new(),
            state_data: String::with_capacity(255),
            source_files: vec![SourceFile::new(path)],
            dst_offset: 0,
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

    pub fn next_char(&mut self) -> Result<Option<char>, Error> {
        match self.reader.next_char()? {
            Some(c) => {
                self.inc_offsets(c.len_utf8());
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

    pub fn inc_offsets(&mut self, offset: usize) {
        if let Some(source_file) = self.source_files.last_mut() {
            source_file.offset += offset;
        }
        self.dst_offset += offset;
    }

    pub fn process_directive(&mut self, directive: Directive) -> Result<(), Error> {
        if let StateEnum::Directive(state) = &self.state {
            match directive {
                Directive::Header => {
                    match self.pass {
                        Pass::ReadInput => {
                            self.dst_offset += HEADER.len();
                        },
                        Pass::WriteOutput => {
                            self.writer.write_all(HEADER)?;
                        }
                    }
                }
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
        self.pass = Pass::ReadInput;
        loop {
            self.state = self.state.clone().advance(self)?;
            if let StateEnum::Finished(_) = self.state {
                break;
            }
        }

        while self.source_files.len() > 1 {
            self.source_files.remove(1);
        }

        self.state = StateEnum::new();
        self.pass = Pass::WriteOutput;
        loop {
            self.state = self.state.clone().advance(self)?;
            if let StateEnum::Finished(_) = self.state {
                break;
            }
        }
        Ok(())
    }

    pub fn current_source_file(&self) -> SourceFile {
        self.source_files.last().unwrap().clone()
    }

    pub fn current_state_data(&self) -> String {
        self.state_data.clone()
    }
}

impl<W: Write> Processor<BufReader<File>, W> {
    pub fn create(input_filename: &str, writer: W) -> Result<Processor<BufReader<File>, W>, Error> {
        Ok(Processor::new(
            CharReader::new(BufReader::new(File::open(input_filename)?)),
            input_filename,
            writer,
        ))
    }
}
