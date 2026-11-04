//! The state machine reading a template: text, `\` escapes and tags.

use crate::Eol;
use crate::directive::Directive;
use crate::error::Error;
use crate::processor::Processor;
use std::fmt::{Display, Formatter};
use std::marker::PhantomData;

#[derive(Clone, Debug)]
/// Reading template text.
pub struct NormalState;
#[derive(Clone, Debug)]
/// After a `\`.
pub struct EscapedState;
#[derive(Clone, Debug)]
/// Inside a tag, after `{{`.
pub struct DirectiveState;
#[derive(Clone, Debug)]
/// At the end of the file.
pub struct FinishedState;

#[derive(Clone, Debug)]
/// A state, typed by its kind so each kind has its own `advance`.
pub struct State<S> {
    _state: PhantomData<S>,
}

#[derive(Clone, Debug)]
/// Any of the states.
pub enum StateEnum {
    Normal(State<NormalState>),
    Escaped(State<EscapedState>),
    Directive(State<DirectiveState>),
    Finished(State<FinishedState>),
}

impl Display for StateEnum {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                StateEnum::Normal(_) => "Normal",
                StateEnum::Escaped(_) => "Escaped",
                StateEnum::Directive(_) => "Directive",
                StateEnum::Finished(_) => "Finished",
            }
        )?;
        Ok(())
    }
}

impl StateEnum {
    /// The initial state, reading text.
    pub fn new() -> StateEnum {
        StateEnum::Normal(State {
            _state: PhantomData,
        })
    }

    /// Reads from the processor's current file and returns the next state.
    pub fn advance(self, processor: &mut Processor) -> Result<Self, Error> {
        match self {
            StateEnum::Normal(state) => state.advance(processor),
            StateEnum::Escaped(state) => state.advance(processor),
            StateEnum::Directive(state) => state.advance(processor),
            StateEnum::Finished(_state) => Err(Error::Finished),
        }
    }
}

impl State<NormalState> {
    /// Writes text and line breaks, and starts an escape at `\` or a tag at `{{`.
    pub fn advance(self, processor: &mut Processor) -> Result<StateEnum, Error> {
        let position = (processor.source_file.line, processor.source_file.column);
        match processor.next_byte()? {
            Some(b) => match b {
                b'\n' => {
                    processor.next_line(Eol::Lf)?;
                    Ok(StateEnum::new())
                }
                b'\r' if processor.next_byte_is(b"\n")? => {
                    processor.next_line(Eol::CrLf)?;
                    Ok(StateEnum::new())
                }
                b'\r' => {
                    processor.next_line(Eol::Cr)?;
                    Ok(StateEnum::new())
                }
                b'\\' => Ok(self.begin_escaped()),
                b'{' if processor.next_byte_is(b"{")? => {
                    processor.state_offset = processor.offset;
                    processor.state_position = position;
                    Ok(self.begin_directive())
                }
                _ => {
                    processor.process_byte(b)?;
                    Ok(StateEnum::new())
                }
            },
            None => Ok(self.finished()),
        }
    }

    pub fn begin_escaped(self) -> StateEnum {
        StateEnum::Escaped(State {
            _state: PhantomData,
        })
    }

    pub fn begin_directive(self) -> StateEnum {
        StateEnum::Directive(State {
            _state: PhantomData,
        })
    }

    pub fn finished(self) -> StateEnum {
        StateEnum::Finished(State {
            _state: PhantomData,
        })
    }
}

impl State<EscapedState> {
    /// A line break continues the line, any other byte is written as is.
    pub fn advance(self, processor: &mut Processor) -> Result<StateEnum, Error> {
        match processor.next_byte()? {
            Some(b'\n') => self.continue_line(processor),
            Some(b'\r') => {
                processor.next_byte_is(b"\n")?;
                self.continue_line(processor)
            }
            Some(b) => {
                processor.process_byte(b)?;
                Ok(self.end_escape())
            }
            None => Err(Error::eof(processor)),
        }
    }

    /// Skips the next line's leading spaces and tabs.
    fn continue_line(self, processor: &mut Processor) -> Result<StateEnum, Error> {
        processor.source_file.next_line();
        while let Some(b' ' | b'\t') = processor.peek_byte()? {
            processor.next_byte()?;
        }
        Ok(self.end_escape())
    }

    pub fn end_escape(self) -> StateEnum {
        StateEnum::new()
    }
}

impl State<DirectiveState> {
    /// Collects the tag text up to `}}`, then parses and processes the tag. A tag can't
    /// contain a line break.
    pub fn advance(self, processor: &mut Processor) -> Result<StateEnum, Error> {
        match processor.next_byte()? {
            Some(b'}') if processor.next_byte_is(b"}")? => {
                let directive = std::str::from_utf8(&processor.state_data)
                    .ok()
                    .and_then(|s| s.parse::<Directive>().ok())
                    .ok_or_else(|| Error::invalid_directive(processor))?;
                processor.process_directive(&directive)
            }
            Some(b) if b != b'\n' && b != b'\r' => {
                processor.state_data.push(b);
                Ok(StateEnum::Directive(State {
                    _state: PhantomData,
                }))
            }
            _ => Err(Error::invalid_directive(processor)),
        }
    }

    pub fn end_directive(&self) -> StateEnum {
        StateEnum::new()
    }
}
