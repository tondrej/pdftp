//! Expanding a template into a PDF file.

use crate::alias::Alias;
use crate::byte_reader::ByteReader;
use crate::conditional::Conditionals;
use crate::directive::{Directive, ENDSTREAM, STREAM};
use crate::error::Error;
use crate::obj::Obj;
use crate::obj_handle::ObjHandle;
use crate::sections::{Sections, XrefError};
use crate::source_file::{Position, SourceFile};
use crate::state::State;
use crate::version::Version;
use crate::{Eol, GenNum, ObjNum};
use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::io;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// A pass over the template.
#[derive(Debug, Copy, Clone)]
enum Pass {
    /// Measures offsets and stream lengths without writing anything.
    First,
    /// Writes the output, using the stream lengths measured in the first pass.
    Second,
}

/// Expands a template into a PDF file.
///
/// Create it with [`Processor::new`] and run it with [`Processor::execute`].
pub struct Processor {
    /// Object numbers assigned to aliases, kept across passes so both passes number alike.
    aliases: HashMap<Alias, (ObjNum, GenNum)>,
    conditionals: Conditionals,
    /// The files being processed, the template first and the innermost include last.
    frames: Vec<Frame>,
    /// The template.
    input: SourceFile,
    /// The variables given to [`Processor::new`], restored at the start of each pass.
    initial_variables: HashMap<String, String>,
    /// The line break, if the last bytes written were one.
    last_eol: Option<Eol>,
    pass: Pass,
    /// The object of the last `{{object}}` tag.
    object: Option<CurrentObject>,
    sections: Sections,
    output_path: PathBuf,
    variables: HashMap<String, String>,
    /// The temporary output file, open during the second pass.
    writer: Option<BufWriter<File>>,
    /// The number of bytes written so far in this pass.
    pub(crate) offset: usize,
    pub(crate) state: State,
    /// The text of the directive being read, between `{{` and `}}`.
    pub(crate) directive_text: Vec<u8>,
    /// The line and column of the opening `{{` of the directive being read.
    pub(crate) directive_position: Position,
}

/// The object of the last `{{object}}` tag, and its stream.
struct CurrentObject {
    key: (ObjNum, GenNum),
    /// The output offset where the data of its stream starts.
    stream_offset: Option<usize>,
    /// `{{streamlen}}` tags that wrote nothing, because the length isn't known yet.
    unwritten_streamlens: usize,
}

/// A file being processed.
struct Frame {
    reader: ByteReader<File>,
    /// The position in the file.
    source_file: SourceFile,
}

impl Frame {
    fn open(source_file: SourceFile) -> io::Result<Self> {
        Ok(Self {
            reader: ByteReader::new(File::open(&source_file.path)?),
            source_file,
        })
    }
}

/// Output of the processor: counted in the first pass, written in the second.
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
    /// Creates a processor for the template at `input_path`, writing to `output_path`, with
    /// the given variables for `{{var}}` and `{{if}}`.
    ///
    /// Fails if the template doesn't exist, or if `output_path` is the template itself. The
    /// output isn't touched until [`Processor::execute`] succeeds.
    pub fn new<P: AsRef<Path>, Q: AsRef<Path>>(
        input_path: P,
        output_path: Q,
        variables: impl IntoIterator<Item = (String, String)>,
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
        let variables: HashMap<String, String> = variables.into_iter().collect();
        Ok(Self {
            sections: Sections::new(),
            output_path: output_path.as_ref().to_path_buf(),
            writer: None,
            pass: Pass::First,
            conditionals: Conditionals::default(),
            frames: vec![],
            object: None,
            aliases: HashMap::new(),
            initial_variables: variables.clone(),
            variables,
            state: State::Normal,
            directive_text: vec![],
            directive_position: Position::START,
            input: source_file,
            offset: 0,
            last_eol: None,
        })
    }

    /// The reader of the file being processed.
    fn mut_reader(&mut self) -> &mut ByteReader<File> {
        &mut self.frames.last_mut().unwrap().reader
    }

    /// The file being processed and the position in it, the template before processing.
    pub(crate) fn source_file(&self) -> &SourceFile {
        self.frames
            .last()
            .map_or(&self.input, |frame| &frame.source_file)
    }

    pub(crate) fn source_file_mut(&mut self) -> &mut SourceFile {
        &mut self.frames.last_mut().unwrap().source_file
    }

    /// The next byte of the file being processed, without consuming it.
    pub(crate) fn peek_byte(&mut self) -> Result<Option<u8>, Error> {
        Ok(self.mut_reader().peek_byte()?)
    }

    /// Whether the next byte is one of `bytes`, without consuming it.
    fn peek_byte_is(&mut self, bytes: &[u8]) -> Result<bool, Error> {
        Ok(self.peek_byte()?.is_some_and(|b| bytes.contains(&b)))
    }

    /// Consumes the next byte, advancing the column. A UTF-8 character counts as one column;
    /// line breaks are counted by [`Processor::next_line`].
    pub(crate) fn next_byte(&mut self) -> Result<Option<u8>, Error> {
        let b = self.mut_reader().next_byte()?;
        // UTF-8 continuation bytes don't start a new column
        if b.is_some_and(|b| b != b'\n' && b != b'\r' && b & 0xc0 != 0x80) {
            self.source_file_mut().position.next_column();
        }
        Ok(b)
    }

    /// Consumes the next byte if it is one of `bytes`.
    pub(crate) fn next_byte_is(&mut self, bytes: &[u8]) -> Result<bool, Error> {
        let result = self.peek_byte_is(bytes)?;
        if result {
            self.next_byte()?;
        }
        Ok(result)
    }

    /// The line break starting with `b`, which was just consumed, if it is one. Consumes the
    /// `\n` of a `\r\n`.
    pub(crate) fn line_break(&mut self, b: u8) -> Result<Option<Eol>, Error> {
        Ok(match b {
            b'\n' => Some(Eol::Lf),
            b'\r' if self.next_byte_is(b"\n")? => Some(Eol::CrLf),
            b'\r' => Some(Eol::Cr),
            _ => None,
        })
    }

    /// Writes a line break from the template, unless it is in a skipped branch, and advances
    /// to the next line.
    pub(crate) fn next_line(&mut self, eol: Eol) -> Result<(), Error> {
        self.source_file_mut().position.next_line();
        let offset = self.offset;
        for &b in eol.as_bytes() {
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
            write!(self, "\n{} {}", sub_section[0].obj_num, sub_section.len())?;
            for obj in sub_section {
                let (offset, gen_num, kind) = match obj.offset {
                    Some(offset) if obj.obj_num == 0 => (offset, obj.gen_num, 'f'),
                    Some(offset) => (offset, obj.gen_num, 'n'),
                    None => (0, 65535, 'f'),
                };
                write!(self, "\n{:010} {:05} {} ", offset, gen_num, kind)?;
            }
        }
        Ok(())
    }

    /// Writes a byte of template text, unless it is in a skipped branch.
    pub(crate) fn process_byte(&mut self, b: u8) -> Result<(), Error> {
        if !self.conditionals.is_active() {
            return Ok(());
        }

        Ok(self.write_all(&[b])?)
    }

    fn get_variable(&self, name: &str) -> Option<String> {
        self.variables.get(name).cloned()
    }

    fn process_def_directive(&mut self, name: &str, value: Option<&str>) -> Result<(), Error> {
        match value {
            Some(value) => {
                self.variables.insert(name.to_string(), value.to_string());
            }
            None => {
                self.variables.entry(name.to_string()).or_default();
            }
        }
        Ok(())
    }

    fn process_else_directive(&mut self) -> Result<(), Error> {
        if !self.conditionals.else_branch() {
            return Err(Error::invalid_directive(self));
        }
        Ok(())
    }

    fn process_endif_directive(&mut self) -> Result<(), Error> {
        if !self.conditionals.close() {
            return Err(Error::invalid_directive(self));
        }
        Ok(())
    }

    fn process_endstream_directive(&mut self) -> Result<(), Error> {
        let eol_size = self.last_eol.map_or(0, |eol| eol.as_bytes().len());
        let Some(object) = self.object.as_mut() else {
            return Err(Error::invalid_directive(self));
        };
        if let Some(stream_offset) = object.stream_offset.take() {
            let stream_len = (self.offset - stream_offset).saturating_sub(eol_size);
            let unwritten = std::mem::take(&mut object.unwritten_streamlens);
            if let Some(obj) = self.sections.current_mut().get_mut(&object.key) {
                obj.stream_len = Some(stream_len);
            }
            // the unwritten lengths will be written in the next pass
            self.offset += stream_len.to_string().len() * unwritten;
        }
        Ok(self.write_all(ENDSTREAM.as_bytes())?)
    }

    fn process_header_directive(&mut self, version: &Version) -> Result<(), Error> {
        writeln!(self, "%PDF-{}.{}", version.major, version.minor)?;
        self.write_all(b"%\xa0\xf2\xa4\xf4")?;
        Ok(())
    }

    fn process_if_directive(&mut self, name: &str, value: Option<&str>) -> Result<(), Error> {
        let matches = match (self.variables.get(name), value) {
            (Some(variable), Some(value)) => variable == value,
            (Some(_), None) => true,
            (None, _) => false,
        };
        self.conditionals.open(matches);
        Ok(())
    }

    fn process_include_directive<P: AsRef<Path>>(&mut self, path: P) -> Result<(), Error> {
        let source_file = SourceFile::new(self.source_file().resolve_path(path)?)?;
        if self
            .frames
            .iter()
            .any(|frame| frame.source_file.path == source_file.path)
        {
            return Err(Error::invalid_directive(self));
        }
        self.frames.push(Frame::open(source_file)?);
        self.state = State::Normal;
        self.directive_text.clear();
        self.process()?;
        self.frames.pop();
        Ok(())
    }

    fn process_includeraw_directive<P: AsRef<Path>>(&mut self, path: P) -> Result<(), Error> {
        let path = self.source_file().resolve_path(path)?;
        let mut file = File::open(path)?;
        match self.pass {
            Pass::First => self.offset += file.metadata()?.len() as usize,
            Pass::Second => {
                io::copy(&mut file, self)?;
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
        write!(self, "{} {} obj", key.0, key.1)?;
        self.object = Some(CurrentObject {
            key,
            stream_offset: None,
            unwritten_streamlens: 0,
        });
        Ok(())
    }

    /// `{{ref}}`: writes an `x y R` reference.
    fn process_ref_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        let (obj_num, gen_num) = self.ensure_object(handle);
        Ok(write!(self, "{} {} R", obj_num, gen_num)?)
    }

    fn process_startxref_directive(&mut self) -> Result<(), Error> {
        match self.sections.xref_offset() {
            Some(xref_offset) if self.sections.current().is_empty() => {
                Ok(write!(self, "startxref\n{}", xref_offset)?)
            }
            _ => Err(Error::invalid_directive(self)),
        }
    }

    fn process_startxrefobj_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        let key = self.ensure_object(handle);
        match self.sections.declared_offset(key) {
            Some(offset) => Ok(write!(self, "startxref\n{}\n", offset)?),
            None => Err(Error::handle_not_found(self, handle)),
        }
    }

    fn process_stream_directive(&mut self) -> Result<(), Error> {
        if self.object.is_none() {
            return Err(Error::invalid_directive(self));
        }
        self.write_all(STREAM.as_bytes())?;
        if self.peek_byte_is(b"\r\n")?
            && let Some(b) = self.next_byte()?
            && let Some(eol) = self.line_break(b)?
        {
            self.next_line(eol)?;
            self.last_eol = None;
        }
        let offset = self.offset;
        if let Some(object) = self.object.as_mut() {
            object.stream_offset = Some(offset);
        }
        Ok(())
    }

    fn process_streamlen_directive(&mut self) -> Result<(), Error> {
        let Some(key) = self.object.as_ref().map(|object| object.key) else {
            return Err(Error::invalid_directive(self));
        };
        let stream_len = self.sections.stream_len(key);
        match (stream_len, self.pass) {
            (Some(stream_len), _) => Ok(write!(self, "{}", stream_len)?),
            (None, Pass::First) => {
                if let Some(object) = self.object.as_mut() {
                    object.unwritten_streamlens += 1;
                }
                Ok(())
            }
            (None, Pass::Second) => Err(Error::invalid_directive(self)),
        }
    }

    fn process_trailer_directive(&mut self) -> Result<(), Error> {
        let Some(&(obj_num, gen_num)) = self.aliases.get("catalog") else {
            return Err(Error::catalog_not_found(self));
        };
        let size = self.sections.max_obj_num() + 1;
        write!(
            self,
            "trailer <</Root {} {} R /Size {}",
            obj_num, gen_num, size
        )?;
        if let Some(offset) = self.sections.prev_xref_offset() {
            write!(self, " /Prev {}", offset)?;
        }
        Ok(self.write_all(b">>")?)
    }

    fn process_trailersize_directive(&mut self) -> Result<(), Error> {
        let size = self.sections.max_obj_num() + 1;
        Ok(write!(self, "{}", size)?)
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
            Some(offset) => Ok(write!(self, "{}", offset)?),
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

    /// Processes a parsed tag. In a skipped branch only `{{if}}`, `{{else}}` and `{{endif}}` are
    /// processed, to keep the nesting.
    pub(crate) fn process_directive(&mut self, directive: &Directive) -> Result<(), Error> {
        match directive {
            Directive::If { name, value } => self.process_if_directive(name, value.as_deref())?,
            Directive::Else => self.process_else_directive()?,
            Directive::EndIf => self.process_endif_directive()?,
            _ if !self.conditionals.is_active() => {}
            Directive::Def { name, value } => self.process_def_directive(name, value.as_deref())?,
            Directive::EndStream => self.process_endstream_directive()?,
            Directive::Header { version } => self.process_header_directive(version)?,
            Directive::Include { path } => self.process_include_directive(path)?,
            Directive::IncludeRaw { path } => self.process_includeraw_directive(path)?,
            Directive::Object { handle } => self.process_object_directive(handle)?,
            Directive::PrevXRef => self.process_prevxref_directive()?,
            Directive::Reference { handle } => self.process_ref_directive(handle)?,
            Directive::StartXRef => self.process_startxref_directive()?,
            Directive::StartXRefObj { handle } => self.process_startxrefobj_directive(handle)?,
            Directive::Stream => self.process_stream_directive()?,
            Directive::StreamLen => self.process_streamlen_directive()?,
            Directive::Trailer => self.process_trailer_directive()?,
            Directive::TrailerSize => self.process_trailersize_directive()?,
            Directive::Undef { name } => self.process_undef_directive(name)?,
            Directive::Var { name } => self.process_var_directive(name)?,
            Directive::XRef => self.process_xref_directive()?,
        }
        self.directive_text.clear();
        Ok(())
    }

    /// Processes the file being processed to its end.
    fn process(&mut self) -> Result<(), Error> {
        loop {
            self.state = self.state.advance(self)?;
            if self.state == State::Finished {
                break;
            }
        }
        Ok(())
    }

    /// Runs both passes and writes the output.
    ///
    /// The output is written to `<output>.tmp` and renamed over the output only when
    /// everything succeeded, so on an error the existing output is left as it was. Running it
    /// again on the same template gives the same output.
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
        self.frames = vec![Frame::open(self.input.clone())?];
        self.pass = mode;
        self.state = State::Normal;
        self.directive_text.clear();
        self.offset = 0;
        self.variables = self.initial_variables.clone();
        self.conditionals = Conditionals::default();
        match mode {
            Pass::First => self.sections = Sections::new(),
            Pass::Second => self.sections.restart(),
        }
        self.object = None;
        self.last_eol = None;
        Ok(())
    }

    /// The objects of the last pass: every declaration or first reference, in every xref
    /// section.
    pub fn objects(&self) -> impl Iterator<Item = &Obj> {
        self.sections.all()
    }

    /// The variables as they are at the end of the last pass, after `{{def}}` and `{{undef}}`.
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
