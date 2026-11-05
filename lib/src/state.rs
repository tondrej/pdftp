//! The state machine reading a template: text, `\` escapes and tags.

use crate::directive::Directive;
use crate::error::Error;
use crate::processor::Processor;

/// What the state machine is reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Template text.
    Normal,
    /// The byte after a `\`.
    Escaped,
    /// A tag, after `{{`.
    Directive,
    /// Nothing more, the end of the file was reached.
    Finished,
}

/// The tag being read.
#[derive(Debug, Default)]
pub struct Tag {
    /// The text between `{{` and `}}`.
    pub text: Vec<u8>,
    /// The line and column of the opening `{{`.
    pub position: (usize, usize),
}

impl State {
    /// Reads from the processor's current file and returns the next state.
    pub fn advance(self, processor: &mut Processor) -> Result<State, Error> {
        match self {
            State::Normal => normal(processor),
            State::Escaped => escaped(processor),
            State::Directive => directive(processor),
            State::Finished => Err(Error::Finished),
        }
    }
}

/// Writes text and line breaks, and starts an escape at `\` or a tag at `{{`.
fn normal(processor: &mut Processor) -> Result<State, Error> {
    let position = (processor.source_file().line, processor.source_file().column);
    let Some(b) = processor.next_byte()? else {
        return Ok(State::Finished);
    };
    if let Some(eol) = processor.line_break(b)? {
        processor.next_line(eol)?;
        return Ok(State::Normal);
    }
    match b {
        b'\\' => Ok(State::Escaped),
        b'{' if processor.next_byte_is(b"{")? => {
            processor.tag.position = position;
            Ok(State::Directive)
        }
        _ => {
            processor.process_byte(b)?;
            Ok(State::Normal)
        }
    }
}

/// A line break continues the line, any other byte is written as is.
fn escaped(processor: &mut Processor) -> Result<State, Error> {
    match processor.next_byte()? {
        Some(b) if processor.line_break(b)?.is_some() => continue_line(processor),
        Some(b) => {
            processor.process_byte(b)?;
            Ok(State::Normal)
        }
        None => Err(Error::eof(processor)),
    }
}

/// Skips the next line's leading spaces and tabs.
fn continue_line(processor: &mut Processor) -> Result<State, Error> {
    processor.source_file_mut().next_line();
    while let Some(b' ' | b'\t') = processor.peek_byte()? {
        processor.next_byte()?;
    }
    Ok(State::Normal)
}

/// Collects the tag text up to `}}`, then parses and processes the tag. A tag can't contain a
/// line break.
fn directive(processor: &mut Processor) -> Result<State, Error> {
    match processor.next_byte()? {
        Some(b'}') if processor.next_byte_is(b"}")? => {
            let directive = std::str::from_utf8(&processor.tag.text)
                .ok()
                .and_then(|s| s.parse::<Directive>().ok())
                .ok_or_else(|| Error::invalid_directive(processor))?;
            processor.process_directive(&directive)?;
            Ok(State::Normal)
        }
        Some(b) if b != b'\n' && b != b'\r' => {
            processor.tag.text.push(b);
            Ok(State::Directive)
        }
        _ => Err(Error::invalid_directive(processor)),
    }
}
