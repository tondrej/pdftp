use crate::conditional::Conditional;
use crate::directive::{Directive, ENDSTREAM, STREAM};
use crate::error::Error;
use crate::obj::{Obj, ObjHandle};
use crate::source_file::SourceFile;
use crate::state::StateEnum;
use crate::{GenNum, ObjNum};
use char_reader::CharReader;
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

pub const HEADER: &[u8] = b"%PDF-1.7\n%\xa0\xf2\xa4\xf4";

#[derive(Debug, Clone)]
enum Mode {
    ReadInput,
    WriteOutput,
}

pub struct Processor {
    readers: Vec<CharReader<BufReader<File>>>,
    writer: BufWriter<File>,
    mode: Mode,
    conditionals: Vec<Conditional>,
    conditionals_result: bool,
    pub aliases: HashMap<String, (ObjNum, GenNum)>,
    pub objects: HashMap<(ObjNum, GenNum), Obj>,
    object: Option<(ObjNum, GenNum)>,
    variables: HashMap<String, String>,
    pub(crate) state_offset: usize,
    pub(crate) state_data: String,
    pub(crate) state: StateEnum,
    pub source_file: SourceFile,
    pub offset: usize,
    pub xref_offset: usize,
}

impl Write for Processor {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self.mode {
            Mode::ReadInput => {
                self.offset += buf.len();
                Ok(buf.len())
            }
            Mode::WriteOutput => {
                let result = self.writer.write(buf)?;
                self.offset += result;
                Ok(result)
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.mode {
            Mode::ReadInput => Ok(()),
            Mode::WriteOutput => self.writer.flush(),
        }
    }
}

impl Processor {
    pub fn new(
        input_path: &str,
        output_path: &str,
        variables: Option<Vec<(String, String)>>,
    ) -> Result<Self, Error> {
        let reader = CharReader::new(BufReader::new(File::open(input_path)?));
        let writer = BufWriter::new(File::create(output_path)?);
        Ok(Self {
            readers: vec![reader],
            writer,
            mode: Mode::ReadInput,
            conditionals: vec![],
            conditionals_result: true,
            objects: HashMap::new(),
            object: None,
            aliases: HashMap::new(),
            variables: match variables {
                Some(variables) => variables
                    .iter()
                    .map(|(name, value)| (String::from(name), String::from(value)))
                    .collect(),
                None => HashMap::new(),
            },
            state: StateEnum::new(),
            state_offset: 0,
            state_data: String::with_capacity(255),
            source_file: SourceFile::new(input_path),
            offset: 0,
            xref_offset: 0,
        })
    }

    pub fn reader(&mut self) -> &mut CharReader<BufReader<File>> {
        self.readers.last_mut().unwrap()
    }

    pub fn resolve_path(&mut self, path: &str) -> Result<String, Error> {
        // absolute
        if Path::is_absolute(path.as_ref()) {
            return Ok(path.to_string());
        }

        // relative to current filename
        let mut path_buf = {
            let mut path_buf = PathBuf::from(self.source_file.path.as_str());
            path_buf.pop();
            path_buf
        };
        path_buf.push(path);
        Ok(path_buf
            .canonicalize()?
            .to_str()
            .ok_or(Error::Io(io::Error::from(io::ErrorKind::InvalidFilename)))?
            .to_string())
    }

    pub fn peek_char(&mut self) -> Result<Option<char>, Error> {
        Ok(self.reader().peek_char()?)
    }

    pub fn peek_char_is(&mut self, c: char) -> Result<bool, Error> {
        match self.peek_char()? {
            Some(p) if p == c => Ok(true),
            _ => Ok(false),
        }
    }

    pub fn next_char(&mut self) -> Result<Option<char>, Error> {
        Ok(self.reader().next_char()?)
    }

    pub fn next_char_is(&mut self, c: char) -> Result<bool, Error> {
        let peek = self.peek_char_is(c)?;
        if peek {
            self.next_char()?;
        }
        Ok(peek)
    }

    pub fn next_line(&mut self) -> Result<(), Error> {
        self.source_file.next_line();
        Ok(())
    }

    pub fn write_xref_table(&mut self) -> Result<(), Error> {
        if self.objects.is_empty() {
            return Ok(());
        }

        self.write_all(b"xref")?;
        let mut objects = self.objects.values().cloned().collect::<Vec<Obj>>();
        objects.sort_by_key(|obj| obj.obj_num);
        objects.insert(
            0,
            Obj {
                obj_num: 0,
                gen_num: 65535,
                offset: Some(0),
                alias: None,
                stream_offset: None,
                stream_len: None,
            },
        );
        let sub_sections = objects.chunk_by(|a, b| b.obj_num == a.obj_num + 1);
        let mut first = true;
        for sub_section in sub_sections {
            for sub_item in sub_section {
                if first {
                    first = false;
                    self.write_all(
                        format!("\n{} {}", sub_item.obj_num, sub_section.len()).as_bytes(),
                    )?;
                }
                if let Some(offset) = sub_item.offset {
                    let kind = if sub_item.obj_num == 0 { 'f' } else { 'n' };
                    self.write_all(
                        format!("\n{:010} {:05} {}", offset, sub_item.gen_num, kind).as_bytes(),
                    )?;
                }
            }
        }
        Ok(())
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
        if !self.eval_conditionals() {
            return Ok(());
        }

        let mut buf = [0u8; 4];
        let data = c.encode_utf8(&mut buf);
        self.write_all(data.as_bytes())?;
        Ok(self.flush()?)
    }

    fn get_variable(&self, name: &str) -> Option<String> {
        self.variables.get(name).cloned()
    }

    fn get_max_obj_num(&self) -> ObjNum {
        self.objects
            .iter()
            .fold(0, |max, n| ObjNum::max(max, n.1.obj_num))
    }

    fn peek_mut_conditional(&mut self) -> Result<&mut Conditional, Error> {
        self.conditionals.last_mut().ok_or({
            Error::InvalidDirective {
                source_file: self.source_file.clone(),
                directive: self.state_data.clone(),
            }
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

    fn process_endstream_directive(&mut self) -> Result<(), Error> {
        match self.object {
            Some((obj_num, gen_num))
                if let Some(obj) = self.objects.get_mut(&(obj_num, gen_num)) =>
            {
                if let Some(stream_offset) = obj.stream_offset {
                    let stream_len = self.offset - stream_offset - 1;
                    obj.stream_len = Some(stream_len);
                    self.inc_offset(format!("{}", stream_len).len())?;
                }
                self.write_all(ENDSTREAM.as_bytes())?;
                Ok(())
            }
            _ => Err(Error::InvalidDirective {
                source_file: self.source_file.clone(),
                directive: ENDSTREAM.to_string(),
            }),
        }
    }

    fn process_header_directive(&mut self) -> Result<(), Error> {
        Ok(self.write_all(HEADER)?)
    }

    fn process_if_directive(&mut self, expression: &String) -> Result<(), Error> {
        self.conditionals.push(Conditional {
            name: String::from(expression),
            on: true,
        });
        self.conditionals_result = self.eval_conditionals();
        Ok(())
    }

    fn process_include_directive(&mut self, path: &str) -> Result<(), Error> {
        let save_source_file = self.source_file.clone();
        let save_state = self.state.clone();
        let save_state_data = self.state_data.clone();

        let path = self.resolve_path(path)?;
        self.source_file = SourceFile::new(&path);
        self.readers
            .push(CharReader::new(BufReader::new(File::open(path)?)));
        self.state = StateEnum::new();
        self.state_data.clear();
        self.process()?;

        self.state_data = save_state_data;
        self.state = save_state;
        self.readers.pop();
        self.source_file = save_source_file;

        Ok(())
    }

    fn inc_offset(&mut self, offset: usize) -> Result<(), Error> {
        self.offset += offset;
        Ok(())
    }

    fn process_includeraw_directive(&mut self, path: &str) -> Result<(), Error> {
        let path = self.resolve_path(path)?;
        let file = File::open(path)?;
        match self.mode {
            Mode::ReadInput => {
                self.inc_offset(file.metadata()?.len() as usize)?;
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
                }
            }
        }
        Ok(())
    }

    fn process_object_directive(&mut self, alias: &str) -> Result<(), Error> {
        match ObjHandle::parse(alias) {
            Some(ObjHandle::Alias(alias)) => match self.mode {
                Mode::ReadInput => {
                    let (obj_num, gen_num) = match self.aliases.get(&alias) {
                        Some(&obj_num) => obj_num,
                        None => (self.get_max_obj_num() + 1, 0),
                    };
                    self.aliases
                        .entry(alias.clone())
                        .or_insert((obj_num, gen_num));
                    self.objects
                        .entry((obj_num, gen_num))
                        .and_modify(|obj| {
                            obj.obj_num = obj_num;
                            obj.gen_num = gen_num;
                            obj.offset = Some(self.offset);
                            obj.alias = Some(alias.clone());
                        })
                        .or_insert(Obj {
                            obj_num,
                            gen_num,
                            offset: Some(self.offset),
                            alias: Some(alias),
                            stream_offset: None,
                            stream_len: None,
                        });
                    self.inc_offset(
                        format!("object {0} {1}", obj_num, gen_num)
                            .to_string()
                            .len(),
                    )?;
                    self.object = Some((obj_num, gen_num));
                    Ok(())
                }
                Mode::WriteOutput => match self.aliases.get(&alias) {
                    Some(key) => match self.objects.get(key) {
                        Some(obj) => {
                            self.write_all(
                                format!("{0} {1} obj", obj.obj_num, obj.gen_num).as_bytes(),
                            )?;
                            Ok(())
                        }
                        None => Err(Error::AliasNotFound {
                            source_file: self.source_file.clone(),
                            alias: alias.clone(),
                        }),
                    },
                    None => Err(Error::AliasNotFound {
                        source_file: self.source_file.clone(),
                        alias: alias.clone(),
                    }),
                },
            },
            Some(ObjHandle::Id(obj_num, gen_num)) => {
                self.objects
                    .entry((obj_num, gen_num))
                    .and_modify(|obj| {
                        obj.obj_num = obj_num;
                        obj.gen_num = gen_num;
                        obj.offset = Some(self.offset);
                        obj.alias = None;
                    })
                    .or_insert(Obj {
                        obj_num,
                        gen_num,
                        offset: Some(self.offset),
                        alias: None,
                        stream_offset: None,
                        stream_len: None,
                    });
                self.object = Some((obj_num, gen_num));
                Ok(())
            }
            _ => Err(Error::InvalidDirective {
                source_file: self.source_file.clone(),
                directive: format!("object {0}", alias),
            }),
        }
    }

    pub fn process_ref_directive(&mut self, reference: &str) -> Result<(), Error> {
        match ObjHandle::parse(reference) {
            Some(ObjHandle::Alias(alias)) => {
                let next_obj_num = self.get_max_obj_num() + 1;
                let (obj_num, gen_num) = {
                    let key = self
                        .aliases
                        .entry(alias.clone())
                        .or_insert((next_obj_num, 0));
                    (key.0, key.1)
                };
                let _ = self.objects.entry((obj_num, gen_num)).or_insert(Obj {
                    obj_num,
                    gen_num,
                    offset: None,
                    alias: Some(alias),
                    stream_offset: None,
                    stream_len: None,
                });
                Ok(self.write_all(format!("{0} {1} R", obj_num, gen_num).as_bytes())?)
            }
            Some(ObjHandle::Id(obj_num, gen_num)) => {
                let _ = self.objects.entry((obj_num, gen_num)).or_insert(Obj {
                    obj_num,
                    gen_num,
                    offset: None,
                    alias: None,
                    stream_offset: None,
                    stream_len: None,
                });
                Ok(self.write_all(format!("{0} {1} R", obj_num, gen_num).as_bytes())?)
            }
            None => Err(Error::InvalidReference {
                source_file: self.source_file.clone(),
                reference: reference.to_string(),
            }),
        }
    }

    fn process_startxref_directive(&mut self) -> Result<(), Error> {
        self.write_all(format!("startxref\n{}", self.xref_offset).as_bytes())?;
        Ok(())
    }

    fn process_startxrefobj_directive(&mut self, reference: &str) -> Result<(), Error> {
        match ObjHandle::parse(reference) {
            Some(ObjHandle::Alias(alias)) => {
                let next_obj_num = self.get_max_obj_num() + 1;
                let (obj_num, gen_num) = {
                    let key = self
                        .aliases
                        .entry(alias.clone())
                        .or_insert((next_obj_num, 0));
                    (key.0, key.1)
                };
                let obj = self.objects.entry((obj_num, gen_num)).or_insert(Obj {
                    obj_num,
                    gen_num,
                    offset: None,
                    alias: Some(alias),
                    stream_offset: None,
                    stream_len: None,
                });
                match obj.offset {
                    Some(offset) => {
                        Ok(self.write_all(format!("startxref\n{}\n", offset).as_bytes())?)
                    }
                    None => Err(Error::AliasNotFound {
                        source_file: self.source_file.clone(),
                        alias: reference.to_string(),
                    }),
                }
            }
            Some(ObjHandle::Id(obj_num, gen_num)) => {
                let obj = self.objects.entry((obj_num, gen_num)).or_insert(Obj {
                    obj_num,
                    gen_num,
                    offset: None,
                    alias: None,
                    stream_offset: None,
                    stream_len: None,
                });
                match obj.offset {
                    Some(offset) => {
                        Ok(self.write_all(format!("startxref\n{}\n", offset).as_bytes())?)
                    }
                    None => Err(Error::AliasNotFound {
                        source_file: self.source_file.clone(),
                        alias: reference.to_string(),
                    }),
                }
            }
            None => Err(Error::InvalidReference {
                source_file: self.source_file.clone(),
                reference: reference.to_string(),
            }),
        }
    }

    fn process_stream_directive(&mut self) -> Result<(), Error> {
        match self.object {
            Some((obj_num, gen_num)) => {
                self.write_all(STREAM.as_bytes())?;
                if let Some(obj) = self.objects.get_mut(&(obj_num, gen_num)) {
                    obj.stream_offset = Some(self.offset + 1);
                }
                Ok(())
            }
            _ => Err(Error::InvalidDirective {
                source_file: self.source_file.clone(),
                directive: "stream".to_string(),
            }),
        }
    }

    fn process_streamlen_directive(&mut self) -> Result<(), Error> {
        match self.object {
            Some((obj_num, gen_num)) if let Some(obj) = self.objects.get(&(obj_num, gen_num)) => {
                if let Some(stream_len) = obj.stream_len {
                    self.write_all(format!("{}", stream_len).as_bytes())?;
                }
                Ok(())
            }
            _ => Err(Error::InvalidDirective {
                source_file: self.source_file.clone(),
                directive: "streamlen".to_string(),
            }),
        }
    }

    fn process_trailer_directive(&mut self) -> Result<(), Error> {
        match self.aliases.get("catalog") {
            Some((obj_num, gen_num)) => {
                self.write_all(
                    format!(
                        r"trailer <</Root {0} {1} R /Size {2}>>",
                        obj_num,
                        gen_num,
                        self.get_max_obj_num() + 1
                    )
                    .as_bytes(),
                )?;
                Ok(())
            }
            None => Err(Error::CatalogNotFound),
        }
    }

    fn process_trailersize_directive(&mut self) -> Result<(), Error> {
        self.write_all(format!("{}", self.get_max_obj_num() + 1).as_bytes())?;
        Ok(())
    }

    fn process_var_directive(&mut self, name: &str) -> Result<(), Error> {
        match self.get_variable(name) {
            Some(value) => {
                self.write_all(value.as_bytes())?;
                Ok(())
            }
            None => Err(Error::VariableNotFound {
                source_file: self.source_file.clone(),
                name: name.to_string(),
            }),
        }
    }

    fn process_xref_directive(&mut self) -> Result<(), Error> {
        self.xref_offset = self.offset;
        self.write_xref_table()
    }

    pub fn process_directive(&mut self, directive: &Directive) -> Result<StateEnum, Error> {
        if !self.conditionals_result {
            return Ok(self.state.clone());
        }

        match self.state.clone() {
            StateEnum::Directive(state) => {
                match directive {
                    Directive::Else => self.process_else_directive()?,
                    Directive::EndIf => self.process_endif_directive()?,
                    Directive::EndStream => self.process_endstream_directive()?,
                    Directive::Header => self.process_header_directive()?,
                    Directive::If { expression } => self.process_if_directive(expression)?,
                    Directive::Include { path } => self.process_include_directive(path)?,
                    Directive::IncludeRaw { path } => self.process_includeraw_directive(path)?,
                    Directive::Object { alias } => self.process_object_directive(alias)?,
                    Directive::Reference { alias } => self.process_ref_directive(alias)?,
                    Directive::StartXRef => self.process_startxref_directive()?,
                    Directive::StartXRefObj { alias } => {
                        self.process_startxrefobj_directive(alias)?
                    }
                    Directive::Stream => self.process_stream_directive()?,
                    Directive::StreamLen => self.process_streamlen_directive()?,
                    Directive::Trailer => self.process_trailer_directive()?,
                    Directive::TrailerSize => self.process_trailersize_directive()?,
                    Directive::Var { name } => self.process_var_directive(name)?,
                    Directive::XRef => self.process_xref_directive()?,
                }
                self.state_data.clear();
                Ok(state.end_directive())
            }
            _ => Err(Error::InvalidState {
                source_file: self.source_file.clone(),
                state: self.state.clone(),
            }),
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
        self.mode = Mode::ReadInput;
        self.process()?;

        self.reset(Mode::WriteOutput)?;
        self.process()
    }

    fn reset(&mut self, mode: Mode) -> Result<(), Error> {
        self.readers = vec![CharReader::new(BufReader::new(File::open(
            self.source_file.path.as_str(),
        )?))];
        self.mode = mode;
        self.state = StateEnum::new();
        self.source_file.line = 0;
        self.source_file.column = 0;
        self.offset = 0;
        Ok(())
    }
}
