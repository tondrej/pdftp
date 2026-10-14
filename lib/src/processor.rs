use std::cell::RefCell;
use crate::conditional::Conditional;
use crate::directive::Directive;
use crate::error::Error;
use crate::source_file::SourceFile;
use crate::state::StateEnum;
use char_reader::CharReader;
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use crate::obj::Obj;

pub const HEADER: &[u8] = b"%PDF-1.7\n%\xa0\xf2\xa4\xf4";

#[derive(Debug, Clone)]
enum Mode {
    ReadInput,
    WriteOutput,
}

pub struct Processor<W: Write> {
    reader: CharReader<BufReader<File>>,
    writer: Rc<RefCell<W>>,
    mode: Mode,
    conditionals: Vec<Conditional>,
    conditionals_result: bool,
    objects: Vec<Obj>,
    variables: HashMap<String, String>,
    pub(crate) state_data: String,
    pub(crate) state: StateEnum,
    pub source_file: SourceFile,
    pub dst_offset: usize,
}

impl<W: Write> Write for Processor<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut writer = self.writer.borrow_mut();
        writer.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut writer = self.writer.borrow_mut();
        writer.flush()
    }
}

impl<W: Write> Processor<W> {
    pub fn new(
        path: &str,
        writer: W,
        variables: Option<Vec<(String, String)>>,
    ) -> Result<Self, Error> {
        let reader = CharReader::new(BufReader::new(File::open(path)?));
        Ok(Self {
            reader,
            writer: Rc::new(RefCell::new(writer)),
            mode: Mode::ReadInput,
            conditionals: vec![],
            conditionals_result: true,
            objects: vec![],
            variables: match variables {
                Some(variables) => variables
                    .iter()
                    .map(|(name, value)| (String::from(name), String::from(value)))
                    .collect(),
                None => HashMap::new(),
            },
            state: StateEnum::new(),
            state_data: String::with_capacity(255),
            source_file: SourceFile::new(path),
            dst_offset: 0,
        })
    }

    pub fn from(other: &Self, path: &str) -> Result<Self, Error> {
        let reader = CharReader::new(BufReader::new(File::open(other.source_file.path.as_str())?));
        Ok(Self {
            reader,
            writer: other.writer.clone(),
            mode: other.mode.clone(),
            conditionals: other.conditionals.clone(),
            conditionals_result: other.eval_conditionals(),
            objects: other.objects.clone(),
            variables: other.variables.clone(),
            state: StateEnum::new(),
            state_data: String::with_capacity(other.state_data.capacity()),
            source_file: SourceFile::new(path),
            dst_offset: 0,
        })
    }

    pub fn resolve_filename(&self, filename: &str) -> Result<String, Error> {
        // absolute
        if Path::is_absolute(filename.as_ref()) {
            return Ok(String::from(filename));
        }

        // relative to current filename
        let mut path = {
            let mut path = PathBuf::from(self.source_file.path.as_str());
            path.pop();
            path
        };
        path.push(filename);
        Ok(path
            .canonicalize()?
            .to_str()
            .ok_or(Error::Io(io::Error::from(io::ErrorKind::InvalidFilename)))?
            .to_string())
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
                self.dst_offset += c.len_utf8();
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

    pub fn eval_conditionals(&self) -> bool {
        self.conditionals
            .iter()
            .all(|c| c.on == self.variables.contains_key(&c.name))
    }

    pub fn inc_column(&mut self) {
        self.source_file.column += 1;
    }

    pub fn process_char(&mut self, c: char) -> Result<(), Error> {
        match self.mode {
            Mode::ReadInput => {
                self.dst_offset += c.len_utf8();
            }
            Mode::WriteOutput => {
                let mut buf = [0u8; 4];
                let data = c.encode_utf8(&mut buf);
                self.write_all(data.as_bytes())?;
                self.flush()?;
                self.dst_offset += data.len();
            }
        }
        Ok(())
    }

    fn peek_mut_conditional(&mut self) -> Result<&mut Conditional, Error> {
        self.conditionals.last_mut().ok_or(Error::InvalidDirective {
            source_file: self.source_file.clone(),
            directive: self.state_data.clone(),
        })
    }

    fn pop_conditional(&mut self) -> Result<Conditional, Error> {
        self.conditionals.pop().ok_or(Error::InvalidDirective {
            source_file: self.source_file.clone(),
            directive: self.state_data.clone(),
        })
    }

    fn process_else_directive(&mut self) -> Result<(), Error> {
        let conditional = self.peek_mut_conditional()?;
        conditional.on = false;
        self.conditionals_result = self.eval_conditionals();
        Ok(())
    }

    fn process_endif_directive(&mut self) -> Result<(), Error> {
        let _ = self.pop_conditional()?;
        self.conditionals_result = self.eval_conditionals();
        Ok(())
    }

    fn process_header_directive(&mut self) -> Result<(), Error> {
        if let Mode::WriteOutput = self.mode {
            self.write_all(HEADER)?;
        }
        self.dst_offset += HEADER.len();
        Ok(())
    }

    fn process_if_directive(&mut self, expression: String) -> Result<(), Error> {
        self.conditionals.push(Conditional {
            name: self.state_data.clone(),
            on: true,
        });
        self.conditionals_result = self.eval_conditionals();
        Ok(())
    }

    fn process_include_directive(&mut self, path: String) -> Result<(), Error> {
        let path = self.resolve_filename(&path)?;
        let mut processor = Self::from(self, &path)?;
        processor.process()
    }

    fn process_includeraw_directive(&mut self, path: String) -> Result<(), Error> {
        let path = self.resolve_filename(&path)?;
        let file = File::open(path)?;
        match self.mode {
            Mode::ReadInput => {
                self.dst_offset += file.metadata()?.len() as usize;
            }
            Mode::WriteOutput => {
                let mut reader = BufReader::new(file);
                loop {
                    let buffer = reader.fill_buf()?;
                    if buffer.is_empty() {
                        break;
                    }
                    self.write_all(buffer)?;
                    self.flush()?;
                    self.dst_offset += buffer.len();
                }
            }
        }
        Ok(())
    }

    fn process_object_directive(&mut self, alias: String) -> Result<(), Error> {

        Ok(())
    }

    fn process_ref_directive(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn process_startxref_directive(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn process_startxrefobj_directive(&mut self, alias: String) -> Result<(), Error> {
        Ok(())
    }

    fn process_streamlen_directive(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn process_trailer_directive(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn process_trailersize_directive(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn process_var_directive(&mut self, name: String) -> Result<(), Error> {
        Ok(())
    }

    fn process_xref_directive(&mut self) -> Result<(), Error> {
        Ok(())
    }

    pub fn process_directive(&mut self, directive: Directive) -> Result<(), Error> {
        if let StateEnum::Directive(state) = self.state.clone() {
            match directive {
                Directive::Else => self.process_else_directive()?,
                Directive::EndIf => self.process_endif_directive()?,
                Directive::Header => self.process_header_directive()?,
                Directive::If { expression } => self.process_if_directive(expression)?,
                Directive::Include { path } => self.process_include_directive(path)?,
                Directive::IncludeRaw { path } => self.process_includeraw_directive(path)?,
                Directive::Object { alias } => self.process_object_directive(alias)?,
                Directive::Reference { alias } => self.process_ref_directive()?,
                Directive::StartXRef => self.process_startxref_directive()?,
                Directive::StartXRefObj { alias } => self.process_startxrefobj_directive(alias)?,
                Directive::StreamLen => self.process_streamlen_directive()?,
                Directive::Trailer => self.process_trailer_directive()?,
                Directive::TrailerSize => self.process_trailersize_directive()?,
                Directive::Var { name } => self.process_var_directive(name)?,
                Directive::XRef => self.process_xref_directive()?,
            }
            self.state_data.clear();
            self.state = state.end_directive();
        }
        Ok(())
    }

    pub fn process(&mut self) -> Result<(), Error> {
        loop {
            self.state = self.state.clone().advance(self)?;
            if let StateEnum::Finished(_) = self.state {
                break;
            }
        }
        Ok(())
    }

    pub fn execute(&mut self) -> Result<(), Error> {
        self.mode = Mode::ReadInput;
        self.process()?;

        self.reset(Mode::WriteOutput)?;
        self.process()
    }

    fn reset(&mut self, pass: Mode) -> Result<(), Error> {
        self.reader = CharReader::new(BufReader::new(File::open(self.source_file.path.as_str())?));
        self.mode = pass;
        self.state = StateEnum::new();
        self.source_file.line = 0;
        self.source_file.column = 0;
        self.dst_offset = 0;
        Ok(())
    }
}
