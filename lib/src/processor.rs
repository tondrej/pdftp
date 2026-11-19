//! Expanding a template into a PDF file.

use crate::alias::Alias;
use crate::byte_reader::ByteReader;
use crate::conditional::Conditionals;
use crate::directive::{Directive, ENDSTREAM, STREAM};
use crate::error::Error;
use crate::obj::{Obj, ObjId};
use crate::obj_handle::ObjHandle;
use crate::source_file::{Position, SourceFile, SourceFileInfo};
use crate::version::Version;
use crate::xref_sections::XRefSections;
use crate::{Eol, ObjNum};
use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::io;
use std::io::{BufWriter, Write};
use std::iter;
use std::path::{Path, PathBuf};

mod state;

use state::State;

/// A pass over the template.
#[derive(Debug, Copy, Clone)]
enum Pass {
    /// Measures offsets and stream lengths without writing anything.
    Measuring,
    /// Writes the output, using the stream lengths measured in the first pass.
    Writing,
}

/// Expands a template into a PDF file.
///
/// Create it with [`Processor::new`] and run it with [`Processor::execute`].
pub struct Processor {
    /// Object numbers assigned to aliases, kept across passes so both passes number alike.
    aliases: HashMap<Alias, ObjId>,
    conditionals: Conditionals,
    /// The files being processed, the template first and the innermost include last.
    source_files: Vec<SourceFile>,
    /// The variables given to [`Processor::new`], restored at the start of each pass.
    initial_variables: HashMap<String, String>,
    /// The object of the last `{{object}}` tag.
    object: Option<CurrentObject>,
    sections: XRefSections,
    output_path: PathBuf,
    variables: HashMap<String, String>,
    output: Output,
    state: State,
    /// The text of the directive being read, between `{{` and `}}`.
    directive_text: Vec<u8>,
    /// The line and column of the opening `{{` of the directive being read.
    directive_position: Position,
}

/// The object of the last `{{object}}` tag, and its stream.
struct CurrentObject {
    id: ObjId,
    /// The output offset where the data of its stream starts.
    stream_offset: Option<usize>,
    /// `{{streamlen}}` tags that wrote nothing, because the length isn't known yet.
    pending_streamlens: usize,
}

/// The output: counted while measuring, written to the file in the writing pass.
#[derive(Default)]
struct Output {
    /// The temporary output file, `None` while measuring.
    file: Option<BufWriter<File>>,
    /// The number of bytes written so far in this pass.
    offset: usize,
    /// The line break, if the last bytes written were one.
    last_eol: Option<Eol>,
}

impl Output {
    fn pass(&self) -> Pass {
        if self.file.is_some() {
            Pass::Writing
        } else {
            Pass::Measuring
        }
    }
}

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = match &mut self.file {
            Some(file) => file.write(buf)?,
            None => buf.len(),
        };
        if written > 0 {
            self.last_eol = None;
        }
        self.offset += written;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        match &mut self.file {
            Some(file) => file.flush(),
            None => Ok(()),
        }
    }
}

impl Processor {
    /// Creates a processor for the template at `input_path`, writing to `output_path`, with
    /// the given variables for `{{var}}` and `{{if}}`. The output isn't touched until
    /// [`Processor::execute`] succeeds.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if the template doesn't exist, or with
    /// [`std::io::ErrorKind::AlreadyExists`] if `output_path` is the template itself.
    pub fn new<P: AsRef<Path>, Q: AsRef<Path>>(
        input_path: P,
        output_path: Q,
        variables: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, Error> {
        let input_file = SourceFile::open(input_path)?;
        if let Ok(output_path) = output_path.as_ref().canonicalize()
            && output_path == input_file.info.path
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("Output file is the input file: {}", output_path.display()),
            )
            .into());
        }
        let variables: HashMap<String, String> = variables.into_iter().collect();
        Ok(Self {
            sections: XRefSections::new(),
            output_path: output_path.as_ref().to_path_buf(),
            output: Output::default(),
            conditionals: Conditionals::default(),
            source_files: vec![input_file],
            object: None,
            aliases: HashMap::new(),
            initial_variables: variables.clone(),
            variables,
            state: State::Normal,
            directive_text: vec![],
            directive_position: Position::START,
        })
    }

    /// The reader of the file being processed.
    fn reader_mut(&mut self) -> &mut ByteReader<File> {
        &mut self
            .source_files
            .last_mut()
            .expect("a file is being processed")
            .reader
    }

    /// The position for an error: the opening `{{` of the directive being read, otherwise the
    /// current position.
    pub(crate) fn location(&self) -> SourceFileInfo {
        let mut source_file = self.source_file().clone();
        if self.state == State::Directive {
            source_file.position = self.directive_position;
        }
        source_file
    }

    /// The text of the directive being read, for error messages.
    pub(crate) fn directive_text(&self) -> String {
        String::from_utf8_lossy(&self.directive_text).into_owned()
    }

    /// The file being processed and the position in it.
    fn source_file(&self) -> &SourceFileInfo {
        &self
            .source_files
            .last()
            .expect("a file is being processed")
            .info
    }

    fn source_file_mut(&mut self) -> &mut SourceFileInfo {
        &mut self
            .source_files
            .last_mut()
            .expect("a file is being processed")
            .info
    }

    /// The next byte of the file being processed, without consuming it.
    fn peek_byte(&mut self) -> Result<Option<u8>, Error> {
        Ok(self.reader_mut().peek_byte()?)
    }

    /// Whether the next byte is one of `bytes`, without consuming it.
    fn peek_byte_is(&mut self, bytes: &[u8]) -> Result<bool, Error> {
        Ok(self.peek_byte()?.is_some_and(|b| bytes.contains(&b)))
    }

    /// Consumes the next byte, advancing the column. A UTF-8 character counts as one column;
    /// line breaks are counted by [`Processor::next_line`].
    fn next_byte(&mut self) -> Result<Option<u8>, Error> {
        let b = self.reader_mut().next_byte()?;
        // UTF-8 continuation bytes don't start a new column
        if b.is_some_and(|b| b != b'\n' && b != b'\r' && b & 0xc0 != 0x80) {
            self.source_file_mut().position.next_column();
        }
        Ok(b)
    }

    /// Consumes the next byte if it is one of `bytes`.
    fn next_byte_is(&mut self, bytes: &[u8]) -> Result<bool, Error> {
        let result = self.peek_byte_is(bytes)?;
        if result {
            self.next_byte()?;
        }
        Ok(result)
    }

    /// The line break starting with `b`, which was just consumed, if it is one. Consumes the
    /// `\n` of a `\r\n`.
    fn line_break(&mut self, b: u8) -> Result<Option<Eol>, Error> {
        Ok(match b {
            b'\n' => Some(Eol::Lf),
            b'\r' if self.next_byte_is(b"\n")? => Some(Eol::CrLf),
            b'\r' => Some(Eol::Cr),
            _ => None,
        })
    }

    /// Writes a line break from the template, unless it is in a skipped branch, and advances
    /// to the next line.
    fn next_line(&mut self, eol: Eol) -> Result<(), Error> {
        self.source_file_mut().position.next_line();
        let offset = self.output.offset;
        for &b in eol.as_bytes() {
            self.process_byte(b)?;
        }
        if self.output.offset != offset {
            self.output.last_eol = Some(eol);
        }
        Ok(())
    }

    /// Writes the xref table of `objects`, sorted by object number. Each free entry points to
    /// the next object number in `free_list`, object 0 to its head and its last one to 0.
    fn write_xref_table(&mut self, objects: &[Obj], free_list: &[ObjNum]) -> Result<(), Error> {
        let next_free = iter::once(0)
            .chain(free_list.iter().copied())
            .zip(free_list.iter().copied().chain(iter::once(0)))
            .collect::<HashMap<_, _>>();
        self.output.write_all(b"xref")?;
        let sub_sections = objects.chunk_by(|a, b| b.id.obj_num == a.id.obj_num + 1);
        for sub_section in sub_sections {
            write!(
                self.output,
                "\n{} {}",
                sub_section[0].id.obj_num,
                sub_section.len()
            )?;
            for obj in sub_section {
                let next_free = next_free.get(&obj.id.obj_num).copied().unwrap_or(0);
                let (offset, gen_num, kind) = match obj.offset {
                    _ if obj.free => (next_free, obj.id.gen_num.saturating_add(1), 'f'),
                    Some(_) if obj.id.obj_num == 0 => (next_free, obj.id.gen_num, 'f'),
                    Some(offset) => (offset, obj.id.gen_num, 'n'),
                    None => (next_free, 65535, 'f'),
                };
                write!(self.output, "\n{offset:010} {gen_num:05} {kind} ")?;
            }
        }
        Ok(())
    }

    /// Writes a byte of template text, unless it is in a skipped branch.
    fn process_byte(&mut self, b: u8) -> Result<(), Error> {
        if !self.conditionals.is_active() {
            return Ok(());
        }

        Ok(self.output.write_all(&[b])?)
    }

    fn process_def_directive(&mut self, name: &str, value: Option<&str>) {
        match value {
            Some(value) => {
                self.variables.insert(name.to_string(), value.to_string());
            }
            None => {
                self.variables.entry(name.to_string()).or_default();
            }
        }
    }

    fn process_else_directive(&mut self) -> Result<(), Error> {
        self.conditionals
            .else_branch()
            .map_err(|_| Error::invalid_directive(self))
    }

    fn process_endif_directive(&mut self) -> Result<(), Error> {
        self.conditionals
            .close()
            .map_err(|_| Error::invalid_directive(self))
    }

    fn process_endstream_directive(&mut self) -> Result<(), Error> {
        let eol_size = self.output.last_eol.map_or(0, |eol| eol.as_bytes().len());
        let Some(object) = self.object.as_mut() else {
            return Err(Error::invalid_directive(self));
        };
        if let Some(stream_offset) = object.stream_offset.take() {
            let stream_len = (self.output.offset - stream_offset).saturating_sub(eol_size);
            let unwritten = std::mem::take(&mut object.pending_streamlens);
            if let Some(obj) = self.sections.current_mut().get_mut(&object.id) {
                obj.stream_len = Some(stream_len);
            }
            // the unwritten lengths will be written in the next pass
            self.output.offset += stream_len.to_string().len() * unwritten;
        }
        Ok(self.output.write_all(ENDSTREAM.as_bytes())?)
    }

    /// `{{freeobject}}`: gives an object declared in an earlier section a free entry in this
    /// one.
    fn process_freeobject_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        let id = match handle {
            ObjHandle::Alias(alias) => self.aliases.get(alias).copied(),
            ObjHandle::Id(id) => Some(*id),
        };
        let Some(obj) = id.and_then(|id| self.sections.find(id)) else {
            return Err(Error::handle_not_found(self, handle));
        };
        if obj.offset.is_none() && !obj.free {
            return Err(Error::handle_not_found(self, handle));
        }
        if obj.free || self.sections.current().contains_key(&obj.id) {
            return Err(Error::invalid_directive(self));
        }
        let obj = Obj {
            offset: None,
            stream_len: None,
            free: true,
            ..obj.clone()
        };
        self.sections.current_mut().insert(obj.id, obj);
        Ok(())
    }

    fn process_header_directive(&mut self, version: &Version) -> Result<(), Error> {
        writeln!(self.output, "%PDF-{}.{}", version.major, version.minor)?;
        self.output.write_all(b"%\xa0\xf2\xa4\xf4")?;
        Ok(())
    }

    fn process_if_directive(&mut self, name: &str, value: Option<&str>) {
        let matches = match (self.variables.get(name), value) {
            (Some(variable), Some(value)) => variable == value,
            (Some(_), None) => true,
            (None, _) => false,
        };
        self.conditionals.open(matches);
    }

    fn process_include_directive(&mut self, path: &Path) -> Result<(), Error> {
        let source_file = SourceFile::open(self.source_file().resolve_path(path)?)?;
        if self
            .source_files
            .iter()
            .any(|other| other.info.path == source_file.info.path)
        {
            return Err(Error::invalid_directive(self));
        }
        self.source_files.push(source_file);
        self.state = State::Normal;
        self.directive_text.clear();
        self.process()?;
        self.source_files.pop();
        Ok(())
    }

    fn process_includeraw_directive(&mut self, path: &Path) -> Result<(), Error> {
        let path = self.source_file().resolve_path(path)?;
        let mut file = File::open(path)?;
        match self.output.pass() {
            Pass::Measuring => {
                self.output.offset +=
                    usize::try_from(file.metadata()?.len()).map_err(io::Error::other)?;
            }
            Pass::Writing => {
                io::copy(&mut file, &mut self.output)?;
            }
        }
        self.output.last_eol = None;
        Ok(())
    }

    fn ensure_object(&mut self, handle: &ObjHandle) -> ObjId {
        let id = match handle {
            ObjHandle::Alias(alias) => {
                let max_obj_num = self.sections.max_obj_num();
                *self
                    .aliases
                    .entry(alias.clone())
                    .or_insert(ObjId::new(max_obj_num + 1, 0))
            }
            ObjHandle::Id(id) => *id,
        };
        if self.sections.find(id).is_none() {
            let obj = new_obj(id, handle);
            self.sections.current_mut().insert(id, obj);
        }
        id
    }

    fn process_object_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        if let ObjHandle::Id(id) = handle
            && self.sections.is_aliased(*id)
        {
            return Err(Error::invalid_directive(self));
        }
        let id = self.ensure_object(handle);
        if self
            .sections
            .current()
            .get(&id)
            .is_some_and(|obj| obj.offset.is_some() || obj.free)
        {
            return Err(Error::invalid_directive(self));
        }
        let offset = self.output.offset;
        self.sections
            .current_mut()
            .entry(id)
            .or_insert_with(|| new_obj(id, handle))
            .offset = Some(offset);
        write!(self.output, "{id} obj")?;
        self.object = Some(CurrentObject {
            id,
            stream_offset: None,
            pending_streamlens: 0,
        });
        Ok(())
    }

    /// `{{ref}}`: writes an `x y R` reference.
    fn process_ref_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        let id = self.ensure_object(handle);
        Ok(write!(self.output, "{id} R")?)
    }

    fn process_startxref_directive(&mut self) -> Result<(), Error> {
        match self.sections.xref_offset() {
            Some(xref_offset) if self.sections.current().is_empty() => {
                Ok(write!(self.output, "startxref\n{xref_offset}")?)
            }
            _ => Err(Error::invalid_directive(self)),
        }
    }

    fn process_startxrefobj_directive(&mut self, handle: &ObjHandle) -> Result<(), Error> {
        let id = self.ensure_object(handle);
        match self.sections.declared_offset(id) {
            Some(offset) => Ok(write!(self.output, "startxref\n{offset}\n")?),
            None => Err(Error::handle_not_found(self, handle)),
        }
    }

    fn process_stream_directive(&mut self) -> Result<(), Error> {
        if self.object.is_none() {
            return Err(Error::invalid_directive(self));
        }
        self.output.write_all(STREAM.as_bytes())?;
        if self.peek_byte_is(b"\r\n")?
            && let Some(b) = self.next_byte()?
            && let Some(eol) = self.line_break(b)?
        {
            self.next_line(eol)?;
            self.output.last_eol = None;
        }
        let offset = self.output.offset;
        if let Some(object) = self.object.as_mut() {
            object.stream_offset = Some(offset);
        }
        Ok(())
    }

    fn process_streamlen_directive(&mut self) -> Result<(), Error> {
        let Some(id) = self.object.as_ref().map(|object| object.id) else {
            return Err(Error::invalid_directive(self));
        };
        let stream_len = self.sections.stream_len(id);
        match (stream_len, self.output.pass()) {
            (Some(stream_len), _) => Ok(write!(self.output, "{stream_len}")?),
            (None, Pass::Measuring) => {
                if let Some(object) = self.object.as_mut() {
                    object.pending_streamlens += 1;
                }
                Ok(())
            }
            (None, Pass::Writing) => Err(Error::invalid_directive(self)),
        }
    }

    fn process_trailer_directive(&mut self) -> Result<(), Error> {
        let Some(&catalog) = self.aliases.get("catalog") else {
            return Err(Error::catalog_not_found(self));
        };
        let size = self.sections.max_obj_num() + 1;
        write!(self.output, "trailer <</Root {catalog} R /Size {size}")?;
        if let Some(offset) = self.sections.prev_xref_offset() {
            write!(self.output, " /Prev {offset}")?;
        }
        Ok(self.output.write_all(b">>")?)
    }

    fn process_trailersize_directive(&mut self) -> Result<(), Error> {
        let size = self.sections.max_obj_num() + 1;
        Ok(write!(self.output, "{size}")?)
    }

    fn process_undef_directive(&mut self, name: &str) {
        self.variables.remove(name);
    }

    fn process_var_directive(&mut self, name: &str) -> Result<(), Error> {
        let Some(value) = self.variables.get(name) else {
            return Err(Error::variable_not_found(self, name));
        };
        Ok(self.output.write_all(value.as_bytes())?)
    }

    fn process_prevxref_directive(&mut self) -> Result<(), Error> {
        match self.sections.prev_xref_offset() {
            Some(offset) => Ok(write!(self.output, "{offset}")?),
            None => Err(Error::invalid_directive(self)),
        }
    }

    fn process_xref_directive(&mut self) -> Result<(), Error> {
        let objects = self
            .sections
            .xref_entries()
            .map_err(|error| Error::xref(self, error))?;
        let free_list = self.sections.free_list();
        let offset = self.output.offset;
        self.write_xref_table(&objects, &free_list)?;
        self.sections.close(offset);
        Ok(())
    }

    /// Processes a parsed tag. In a skipped branch only `{{if}}`, `{{else}}` and `{{endif}}` are
    /// processed, to keep the nesting.
    fn process_directive(&mut self, directive: &Directive) -> Result<(), Error> {
        match directive {
            Directive::If { name, value } => self.process_if_directive(name, value.as_deref()),
            Directive::Else => self.process_else_directive()?,
            Directive::EndIf => self.process_endif_directive()?,
            _ if !self.conditionals.is_active() => {}
            Directive::Def { name, value } => self.process_def_directive(name, value.as_deref()),
            Directive::EndStream => self.process_endstream_directive()?,
            Directive::FreeObject { handle } => self.process_freeobject_directive(handle)?,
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
            Directive::Undef { name } => self.process_undef_directive(name),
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
    /// The output is written to a new temporary file next to it, `<output>.tmp`, or
    /// `<output>.1.tmp`, `<output>.2.tmp` and so on if that exists, and renamed over the output
    /// only when everything succeeded. On an error the existing output is left as it was, and
    /// no existing file is touched. Running it again on the same template gives the same
    /// output.
    ///
    /// # Errors
    ///
    /// Any [`Error`] from processing the template, e.g. an invalid directive, a missing included
    /// file or a failure to write the output.
    pub fn execute(&mut self) -> Result<(), Error> {
        let mut temp_path = None;
        let result = self.write_output(&mut temp_path);
        self.output.file = None;
        if result.is_err()
            && let Some(temp_path) = temp_path
        {
            let _ = fs::remove_file(temp_path);
        }
        result
    }

    fn write_output(&mut self, temp_path: &mut Option<PathBuf>) -> Result<(), Error> {
        self.reset(None)?;
        self.process()?;
        if !self.conditionals.is_empty() {
            return Err(Error::eof(self));
        }

        let (path, file) = create_temp_file(&self.output_path)?;
        let path = temp_path.insert(path);
        self.reset(Some(BufWriter::new(file)))?;
        self.process()?;
        self.output.flush()?;

        self.output.file = None;
        fs::rename(path, &self.output_path)?;
        Ok(())
    }

    /// Starts a pass: the measuring pass without a file, the writing pass with one.
    fn reset(&mut self, file: Option<BufWriter<File>>) -> Result<(), Error> {
        self.output = Output {
            file,
            ..Output::default()
        };
        self.source_files.truncate(1);
        self.source_files[0] = SourceFile::open(&self.source_files[0].info.path)?;
        self.state = State::Normal;
        self.directive_text.clear();
        self.variables = self.initial_variables.clone();
        self.conditionals = Conditionals::default();
        match self.output.pass() {
            Pass::Measuring => self.sections = XRefSections::new(),
            Pass::Writing => self.sections.restart(),
        }
        self.object = None;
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

/// Creates a new temporary file for `output_path`: `<output>.tmp`, or the first of
/// `<output>.1.tmp`, `<output>.2.tmp` and so on that doesn't exist. An existing file, e.g. a
/// template with such a name, is never opened.
fn create_temp_file(output_path: &Path) -> io::Result<(PathBuf, File)> {
    for n in 0usize.. {
        let extension = match n {
            0 => "tmp".to_string(),
            n => format!("{n}.tmp"),
        };
        let path = output_path.with_added_extension(extension);
        match File::create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    unreachable!("there is always a free temporary file name")
}

fn new_obj(id: ObjId, handle: &ObjHandle) -> Obj {
    Obj {
        id,
        offset: None,
        alias: match handle {
            ObjHandle::Alias(alias) => Some(alias.clone()),
            ObjHandle::Id(_) => None,
        },
        stream_len: None,
        free: false,
    }
}
