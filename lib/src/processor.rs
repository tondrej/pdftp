use crate::conditional::Conditional;
use crate::directive::Directive;
use crate::error::Error;
use crate::source_file::SourceFile;
use crate::state::StateEnum;
use char_reader::CharReader;
use std::fs::File;
use std::io::{BufReader, Write};

pub const HEADER: &[u8] = b"%PDF-1.7\n%\xa0\xf2\xa4\xf4";

enum Pass {
    ReadInput,
    WriteOutput,
}

pub struct Processor<W: Write> {
    reader: CharReader<BufReader<File>>,
    writer: W,
    pass: Pass,
    conditionals: Vec<Conditional>,
    pub(crate) state_data: String,
    pub(crate) state: StateEnum,
    pub source_file: SourceFile,
    pub dst_offset: usize,
}

impl<W: Write> Processor<W> {
    pub fn new(path: &str, writer: W) -> Result<Self, Error> {
        let reader = CharReader::new(BufReader::new(File::open(path)?));
        Ok(Self {
            reader,
            writer,
            pass: Pass::ReadInput,
            conditionals: vec![],
            state: StateEnum::new(),
            state_data: String::with_capacity(255),
            source_file: SourceFile::new(path),
            dst_offset: 0,
        })
    }

    pub fn from(other: &Self, writer: W) -> Result<Self, Error> {
        let reader = CharReader::new(BufReader::new(File::open(other.source_file.path.as_str())?));
        Ok(Self {
            reader,
            writer,
            pass: Pass::WriteOutput,
            conditionals: other.conditionals.clone(),
            state: StateEnum::new(),
            state_data: String::with_capacity(other.state_data.capacity()),
            source_file: other.source_file.clone(),
            dst_offset: 0,
        })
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
                self.inc_offset(c.len_utf8());
                match c {
                    '\n' => self.next_line(),
                    '\r' if self.next_char_is('\n')? => self.next_line(),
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
        self.source_file.next_line();
    }

    pub fn inc_column(&mut self) {
        self.source_file.column += 1;
    }

    pub fn inc_offset(&mut self, offset: usize) {
        self.dst_offset += offset;
    }

    pub fn process_directive(&mut self, directive: Directive) -> Result<(), Error> {
        if let StateEnum::Directive(state) = &self.state {
            match directive {
                Directive::Else => {
                    match self.conditionals.last_mut() {
                        Some(conditional) => {
                            conditional.on = false;
                        },
                        None => return Err(Error::InvalidDirective { source_file: self.source_file.clone(), directive: self.state_data.clone() })
                    }
                }
                Directive::EndIf => {
                    if self.conditionals.pop().is_none() {
                        return Err(Error::InvalidDirective { source_file: self.source_file.clone(), directive: self.state_data.clone() })
                    }
                }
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
                Directive::If => {
                    self.conditionals.push(Conditional { name: self.state_data.clone(), on: true });
                }
                Directive::Include { .. } => {}
                Directive::IncludeRaw { .. } => {}
                Directive::Object { .. } => {}
                Directive::Reference { .. } => {}
                Directive::StartXRef => {}
                Directive::StartXRefObj { .. } => {}
                Directive::StreamLen => {}
                Directive::Trailer => {}
                Directive::TrailerSize => {}
                Directive::Var { .. } => {}
                Directive::XRef => {}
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

        self.reset(Pass::WriteOutput)?;
        loop {
            self.state = self.state.clone().advance(self)?;
            if let StateEnum::Finished(_) = self.state {
                break;
            }
        }
        Ok(())
    }

    fn reset(&mut self, pass: Pass) -> Result<(), Error> {
        self.reader = CharReader::new(BufReader::new(File::open(self.source_file.path.as_str())?));
        self.pass = pass;
        self.state = StateEnum::new();
        self.source_file.line = 0;
        self.source_file.column = 0;
        self.dst_offset = 0;
        Ok(())
    }
}