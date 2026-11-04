use crate::alias::Alias;
use crate::byte_reader::ByteReader;
use crate::conditional::Conditional;
use crate::directive::{Directive, ENDSTREAM, STREAM};
use crate::error::Error;
use crate::obj::Obj;
use crate::obj_handle::ObjHandle;
use crate::sections::{Sections, XrefError};
use crate::source_file::SourceFile;
use crate::state::StateEnum;
use crate::version::Version;
use crate::{Eol, GenNum, ObjNum};
use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::io;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Copy, Clone)]
enum Pass {
    First,
    Second,
}

pub struct Processor {
    aliases: HashMap<Alias, (ObjNum, GenNum)>,
    conditionals: Vec<Conditional>,
    conditionals_result: bool,
    includes: Vec<PathBuf>,
    initial_variables: HashMap<String, String>,
    last_eol: Option<Eol>,
    pass: Pass,
    object: Option<(ObjNum, GenNum)>,
    readers: Vec<ByteReader<File>>,
    sections: Sections,
    stream_offset: Option<usize>,
    // {{streamlen}} tags of the current object that wrote nothing, because the length isn't known yet
    unwritten_streamlens: usize,
    output_path: PathBuf,
    variables: HashMap<String, String>,
    writer: Option<BufWriter<File>>,
    pub(crate) offset: usize,
    pub(crate) source_file: SourceFile,
    pub(crate) state: StateEnum,
    pub(crate) state_data: Vec<u8>,
    pub(crate) state_offset: usize,
    pub(crate) state_position: (usize, usize),
}

impl Write for Processor {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if !buf.is_empty() {
            self.last_eol = None;
        }
        match self.pass {
            Pass::First => {
                self.offset += buf.len();
                Ok(buf.len())
            }
            Pass::Second => match self.writer.as_mut() {
                Some(writer) => {
                    let result = writer.write(buf)?;
                    self.offset += result;
                    Ok(result)
                }
                None => Err(io::Error::other("Output file not open")),
            },
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.pass {
            Pass::First => Ok(()),
            Pass::Second => match self.writer.as_mut() {
                Some(writer) => writer.flush(),
                None => Ok(()),
            },
        }
    }
}

impl Processor {
    pub fn new<P: AsRef<Path>, Q: AsRef<Path>>(
        input_path: P,
        output_path: Q,
        variables: Option<Vec<(String, String)>>,
    ) -> Result<Self, Error> {
        let source_file = SourceFile::new(input_path)?;
        if let Ok(output_path) = output_path.as_ref().canonicalize()
            && output_path == source_file.path
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("Output file is the input file: {:?}", output_path),
            )
            .into());
        }
        let variables: HashMap<String, String> = match variables {
            Some(variables) => variables.into_iter().collect(),
            None => HashMap::new(),
        };
        Ok(Self {
            readers: vec![],
            sections: Sections::new(),
            stream_offset: None,
            unwritten_streamlens: 0,
            output_path: output_path.as_ref().to_path_buf(),
            writer: None,
            pass: Pass::First,
            conditionals: vec![],
            conditionals_result: true,
            includes: vec![],
            object: None,
            aliases: HashMap::new(),
            initial_variables: variables.clone(),
            variables,
            state: StateEnum::new(),
            state_offset: 0,
            state_position: (1, 1),
            state_data: Vec::with_capacity(255),
            source_file,
            offset: 0,
            last_eol: None,
        })
    }

    pub fn mut_reader(&mut self) -> &mut ByteReader<File> {
        self.readers.last_mut().unwrap()
    }

    pub fn peek_byte(&mut self) -> Result<Option<u8>, Error> {
        Ok(self.mut_reader().peek_byte()?)
    }

    pub fn peek_byte_is(&mut self, bytes: &[u8]) -> Result<bool, Error> {
        if let Some(b) = self.peek_byte()? {
            Ok(bytes.contains(&b))
        } else {
            Ok(false)
        }
    }

    pub fn next_byte(&mut self) -> Result<Option<u8>, Error> {
        let b = self.mut_reader().next_byte()?;
        // UTF-8 continuation bytes don't start a new column
        if b.is_some_and(|b| b != b'\n' && b != b'\r' && b & 0xc0 != 0x80) {
            self.source_file.next_column();
        }
        Ok(b)
    }

    pub fn next_byte_is(&mut self, bytes: &[u8]) -> Result<bool, Error> {
        let result = self.peek_byte_is(bytes)?;
        if result {
            self.next_byte()?;
        }
        Ok(result)
    }

    pub fn next_line(&mut self, eol: Eol) -> Result<(), Error> {
        self.source_file.next_line();
        let offset = self.offset;
        let bytes: &[u8] = match eol {
            Eol::Cr => b"\r",
            Eol::Lf => b"\n",
            Eol::CrLf => b"\r\n",
        };
        for &b in bytes {
            self.process_byte(b)?;
        }
        if self.offset != offset {
            self.last_eol = Some(eol);
        }
        Ok(())
    }

    fn write_xref_table(&mut self, objects: &[Obj]) -> Result<(), Error> {
        self.write_all(b"xref")?;
        let sub_sections = objects.chunk_by(|a, b| b.obj_num == a.obj_num + 1);
        for sub_section in sub_sections {
            let mut first = true;
            for sub_item in sub_section {
                if first {
                    first = false;
                    self.write_all(
                        format!("\n{} {}", sub_item.obj_num, sub_section.len()).as_bytes(),
                    )?;
                }
                let (offset, gen_num, kind) = match sub_item.offset {
                    Some(offset) if sub_item.obj_num == 0 => (offset, sub_item.gen_num, 'f'),
                    Some(offset) => (offset, sub_item.gen_num, 'n'),
                    None => (0, 65535, 'f'),
                };
                self.write_all(format!("\n{:010} {:05} {} ", offset, gen_num, kind).as_bytes())?;
            }
        }
        Ok(())
    }

    pub fn eval_conditionals(&self) -> bool {
        // `on` is false in the else branch, which is taken when the condition doesn't match
        self.conditionals.iter().all(|c| c.matches == c.on)
    }

    pub fn process_byte(&mut self, b: u8) -> Result<(), Error> {
        if !self.conditionals_result {
            return Ok(());
        }

        Ok(self.write_all(&[b])?)
    }

    fn get_variable(&self, name: &str) -> Option<String> {
        self.variables.get(name).cloned()
    }

    fn process_def_directive(&mut self, name: &str, value: Option<&str>) -> Result<(), Error> {
        self.variables
            .entry(name.to_string())
            .and_modify(|v| {
                if let Some(value) = value {
                    *v = value.to_string();
                }
            })
            .or_insert(value.unwrap_or("").to_string());
        Ok(())
    }

    fn process_else_directive(&mut self) -> Result<(), Error> {
        let conditional = match self.conditionals.last_mut() {
            Some(conditional) if conditional.on => conditional,
            _ => return Err(Error::invalid_directive(self)),
        };
        conditional.on = false;
        self.conditionals_result = self.eval_conditionals();
        Ok(())
    }

    fn process_endif_directive(&mut self) -> Result<(), Error> {
        let _ = self
            .conditionals
            .pop()
            .ok_or(Error::invalid_directive(self))?;
        self.conditionals_result = self.eval_conditionals();
        Ok(())
    }

    fn process_endstream_directive(&mut self) -> Result<(), Error> {
        match self.object {
            Some(key) => {
                let eol_size = match self.last_eol {
                    Some(Eol::Cr) => 1usize,
                    Some(Eol::Lf) => 1usize,
                    Some(Eol::CrLf) => 2usize,
                    None => 0usize,
                };
                if let Some(stream_offset) = self.stream_offset.take() {
                    let stream_len = (self.offset - stream_offset).saturating_sub(eol_size);
                    if let Some(obj) = self.sections.current_mut().get_mut(&key) {
                        obj.stream_len = Some(stream_len);
                    }
                    // the unwritten lengths will be written in the next pass
                    self.offset += format!("{}", stream_len).len() * self.unwritten_streamlens;
                    self.unwritten_streamlens = 0;
                }
                self.write_all(ENDSTREAM.as_bytes())?;
                Ok(())
            }
            _ => Err(Error::invalid_directive(self)),
        }
    }

    fn process_header_directive(&mut self, version: &Version) -> Result<(), Error> {
        self.write_all(format!("%PDF-{}.{}\n", version.major, version.minor).as_bytes())?;
        self.write_all(b"%\xa0\xf2\xa4\xf4")?;
        Ok(())
    }

    fn process_if_directive(&mut self, name: &str, value: Option<&str>) -> Result<(), Error> {
        let matches = match (self.variables.get(name), value) {
            (Some(variable), Some(value)) => variable == value,
            (Some(_), None) => true,
            (None, _) => false,
        };
        self.conditionals.push(Conditional { matches, on: true });
        self.conditionals_result = self.eval_conditionals();
        Ok(())
    }

    fn save_context(&mut self) -> Result<(SourceFile, StateEnum, Vec<u8>), Error> {
        let save_source_file = self.source_file.clone();
        let save_state = self.state.clone();
        let save_state_data = self.state_data.clone();

        Ok((save_source_file, save_state, save_state_data))
    }

    fn init_context<P: AsRef<Path>>(&mut self, path: P) -> Result<(), Error> {
        let source_file = SourceFile::new(self.source_file.resolve_path(path)?)?;
        if self.includes.contains(&source_file.path) {
            return Err(Error::invalid_directive(self));
        }
        self.includes.push(source_file.path.clone());
        self.source_file = source_file;
        self.state = StateEnum::new();
        self.state_data.clear();
        self.readers
            .push(ByteReader::new(File::open(&self.source_file.path)?));
        Ok(())
    }

    fn restore_context(
        &mut self,
        save_source_file: SourceFile,
        save_state: StateEnum,
        save_state_data: Vec<u8>,
    ) {
        self.state_data = save_state_data;
        self.state = save_state;
        self.source_file = save_source_file;
        self.includes.pop();
        self.readers.pop();
    }

    fn process_include_directive<P: AsRef<Path>>(&mut self, path: P) -> Result<(), Error> {
        let (save_source_file, save_state, save_state_data) = self.save_context()?;
        self.init_context(path)?;
        self.process()?;
        self.restore_context(save_source_file, save_state, save_state_data);
        Ok(())
    }

    fn process_includeraw_directive<P: AsRef<Path>>(&mut self, path: P) -> Result<(), Error> {
        let path = self.source_file.resolve_path(path)?;
        let file = File::open(path)?;
        match self.pass {
            Pass::First => {
                self.offset += file.metadata()?.len() as usize;
            }
            Pass::Second => {
                let mut reader = BufReader::new(file);
                loop {
                    let len = {
                        let buffer = reader.fill_buf()?;
                        self.write_all(buffer)?;
                        buffer.len()
                    };
                    if len == 0 {
                        break;
                    }
                    reader.consume(len);
                }
            }
        }
        self.last_eol = None;
        Ok(())
    }

    fn ensure_object(&mut self, handle: &ObjHandle) -> (ObjNum, GenNum) {
        let key = match handle {
            ObjHandle::Alias(alias) => {
                let max_obj_num = self.sections.max_obj_num();
                *self
                    .aliases
                    .entry(alias.clone())
                    .or_insert((max_obj_num + 1, 0))
            }
            ObjHandle::Id(obj_num, gen_num) => (*obj_num, *gen_num),
        };
        if self.sections.find(key).is_none() {
            let obj = new_obj(key, handle);
            self.sections.current_mut().insert(key, obj);
        }
        key
    }

    fn process_object_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        if let ObjHandle::Id(obj_num, gen_num) = handle
            && self.sections.is_aliased((*obj_num, *gen_num))
        {
            return Err(Error::invalid_directive(self));
        }
        let key = self.ensure_object(handle);
        if self
            .sections
            .current()
            .get(&key)
            .is_some_and(|obj| obj.offset.is_some())
        {
            return Err(Error::invalid_directive(self));
        }
        let offset = self.offset;
        self.sections
            .current_mut()
            .entry(key)
            .or_insert_with(|| new_obj(key, handle))
            .offset = Some(offset);
        self.write_all(format!("{0} {1} obj", key.0, key.1).as_bytes())?;
        self.object = Some(key);
        self.stream_offset = None;
        self.unwritten_streamlens = 0;
        Ok(())
    }

    pub fn process_ref_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        let (obj_num, gen_num) = self.ensure_object(handle);
        Ok(self.write_all(format!("{0} {1} R", obj_num, gen_num).as_bytes())?)
    }

    fn process_startxref_directive(&mut self) -> Result<(), Error> {
        match self.sections.xref_offset() {
            Some(xref_offset) if self.sections.current().is_empty() => {
                Ok(self.write_all(format!("startxref\n{}", xref_offset).as_bytes())?)
            }
            _ => Err(Error::invalid_directive(self)),
        }
    }

    fn process_startxrefobj_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        let key = self.ensure_object(handle);
        match self.sections.declared_offset(key) {
            Some(offset) => Ok(self.write_all(format!("startxref\n{}\n", offset).as_bytes())?),
            None => Err(Error::handle_not_found(self, handle)),
        }
    }

    fn process_stream_directive(&mut self) -> Result<(), Error> {
        match self.object {
            Some(_) => {
                self.write_all(STREAM.as_bytes())?;
                if self.peek_byte_is(b"\r\n")? {
                    match self.next_byte()? {
                        Some(b'\r') if self.next_byte_is(b"\n")? => {
                            self.next_line(Eol::CrLf)?;
                        }
                        Some(b'\r') => {
                            self.next_line(Eol::Cr)?;
                        }
                        Some(b'\n') => {
                            self.next_line(Eol::Lf)?;
                        }
                        _ => {}
                    }
                    self.last_eol = None;
                }
                self.stream_offset = Some(self.offset);
                Ok(())
            }
            _ => Err(Error::invalid_directive(self)),
        }
    }

    fn process_streamlen_directive(&mut self) -> Result<(), Error> {
        let Some(key) = self.object else {
            return Err(Error::invalid_directive(self));
        };
        let stream_len = self.sections.stream_len(key);
        match (stream_len, self.pass) {
            (Some(stream_len), _) => {
                self.write_all(format!("{}", stream_len).as_bytes())?;
                Ok(())
            }
            (None, Pass::First) => {
                self.unwritten_streamlens += 1;
                Ok(())
            }
            (None, Pass::Second) => Err(Error::invalid_directive(self)),
        }
    }

    fn process_trailer_directive(&mut self) -> Result<(), Error> {
        match self.aliases.get("catalog") {
            Some((obj_num, gen_num)) => {
                let prev = match self.sections.prev_xref_offset() {
                    Some(offset) => format!(" /Prev {}", offset),
                    None => String::new(),
                };
                self.write_all(
                    format!(
                        r"trailer <</Root {0} {1} R /Size {2}{3}>>",
                        obj_num,
                        gen_num,
                        self.sections.max_obj_num() + 1,
                        prev
                    )
                    .as_bytes(),
                )?;
                Ok(())
            }
            None => Err(Error::catalog_not_found(self)),
        }
    }

    fn process_trailersize_directive(&mut self) -> Result<(), Error> {
        self.write_all(format!("{}", self.sections.max_obj_num() + 1).as_bytes())?;
        Ok(())
    }

    fn process_undef_directive(&mut self, name: &str) -> Result<(), Error> {
        self.variables.remove(name);
        Ok(())
    }

    fn process_var_directive(&mut self, name: &str) -> Result<(), Error> {
        match self.get_variable(name) {
            Some(value) => {
                self.write_all(value.as_bytes())?;
                Ok(())
            }
            None => Err(Error::variable_not_found(self, name)),
        }
    }

    fn process_prevxref_directive(&mut self) -> Result<(), Error> {
        match self.sections.prev_xref_offset() {
            Some(offset) => Ok(self.write_all(format!("{}", offset).as_bytes())?),
            None => Err(Error::invalid_directive(self)),
        }
    }

    fn process_xref_directive(&mut self) -> Result<(), Error> {
        let objects = match self.sections.xref_entries() {
            Ok(objects) => objects,
            Err(XrefError::DuplicateObject {
                obj_num,
                gen_num1,
                gen_num2,
            }) => return Err(Error::duplicate_object(self, obj_num, gen_num1, gen_num2)),
            Err(XrefError::UndeclaredGeneration {
                obj_num,
                gen_num1,
                gen_num2,
            }) => {
                return Err(Error::undeclared_generation(
                    self, obj_num, gen_num1, gen_num2,
                ));
            }
        };
        let offset = self.offset;
        self.write_xref_table(&objects)?;
        self.sections.close(offset);
        Ok(())
    }

    pub fn process_directive(&mut self, directive: &Directive) -> Result<StateEnum, Error> {
        let state = self.state.clone();
        if !self.conditionals_result {
            return match state {
                StateEnum::Directive(state) => {
                    match directive {
                        Directive::If { name, value } => {
                            self.process_if_directive(name, value.as_ref().map(|v| v.as_str()))?
                        }
                        Directive::Else => self.process_else_directive()?,
                        Directive::EndIf => self.process_endif_directive()?,
                        _ => {}
                    }
                    self.state_data.clear();
                    Ok(state.end_directive())
                }
                _ => Err(Error::invalid_state(self)),
            };
        }

        match state {
            StateEnum::Directive(state) => {
                match directive {
                    Directive::Def { name, value } => {
                        self.process_def_directive(name, value.as_ref().map(|v| v.as_str()))?
                    }
                    Directive::Else => self.process_else_directive()?,
                    Directive::EndIf => self.process_endif_directive()?,
                    Directive::EndStream => self.process_endstream_directive()?,
                    Directive::Header { version } => self.process_header_directive(version)?,
                    Directive::If { name, value } => {
                        self.process_if_directive(name, value.as_ref().map(|v| v.as_str()))?
                    }
                    Directive::Include { path } => self.process_include_directive(path)?,
                    Directive::IncludeRaw { path } => self.process_includeraw_directive(path)?,
                    Directive::Object { handle } => self.process_object_directive(handle)?,
                    Directive::PrevXRef => self.process_prevxref_directive()?,
                    Directive::Reference { handle } => self.process_ref_directive(handle)?,
                    Directive::StartXRef => self.process_startxref_directive()?,
                    Directive::StartXRefObj { handle } => {
                        self.process_startxrefobj_directive(handle)?
                    }
                    Directive::Stream => self.process_stream_directive()?,
                    Directive::StreamLen => self.process_streamlen_directive()?,
                    Directive::Trailer => self.process_trailer_directive()?,
                    Directive::TrailerSize => self.process_trailersize_directive()?,
                    Directive::Undef { name } => self.process_undef_directive(name)?,
                    Directive::Var { name } => self.process_var_directive(name)?,
                    Directive::XRef => self.process_xref_directive()?,
                }
                self.state_data.clear();
                Ok(state.end_directive())
            }
            _ => Err(Error::invalid_state(self)),
        }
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
        let mut temp_path = self.output_path.clone().into_os_string();
        temp_path.push(".tmp");
        let temp_path = PathBuf::from(temp_path);
        let result = self.write_output(&temp_path);
        if self.writer.take().is_some() {
            let _ = fs::remove_file(&temp_path);
        }
        result
    }

    fn write_output(&mut self, temp_path: &Path) -> Result<(), Error> {
        self.reset(Pass::First)?;
        self.process()?;
        if !self.conditionals.is_empty() {
            return Err(Error::eof(self));
        }

        self.writer = Some(BufWriter::new(File::create(temp_path)?));
        self.reset(Pass::Second)?;
        self.process()?;
        self.flush()?;

        self.writer = None;
        if let Err(error) = fs::rename(temp_path, &self.output_path) {
            let _ = fs::remove_file(temp_path);
            return Err(error.into());
        }
        Ok(())
    }

    fn reset(&mut self, mode: Pass) -> Result<(), Error> {
        self.readers = vec![ByteReader::new(File::open(&self.source_file.path)?)];
        self.includes = vec![self.source_file.path.clone()];
        self.pass = mode;
        self.state = StateEnum::new();
        self.state_data.clear();
        self.source_file.line = 1;
        self.source_file.column = 1;
        self.offset = 0;
        self.variables = self.initial_variables.clone();
        self.conditionals.clear();
        self.conditionals_result = true;
        match mode {
            Pass::First => self.sections = Sections::new(),
            Pass::Second => self.sections.restart(),
        }
        self.stream_offset = None;
        self.unwritten_streamlens = 0;
        self.object = None;
        self.last_eol = None;
        Ok(())
    }

    pub fn objects(&self) -> impl Iterator<Item = &Obj> {
        self.sections.all()
    }

    pub fn variables(&self) -> impl Iterator<Item = (&String, &String)> {
        self.variables.iter()
    }
}

fn new_obj((obj_num, gen_num): (ObjNum, GenNum), handle: &ObjHandle) -> Obj {
    Obj {
        obj_num,
        gen_num,
        offset: None,
        alias: match handle {
            ObjHandle::Alias(alias) => Some(alias.clone()),
            _ => None,
        },
        stream_len: None,
    }
}
