use crate::error::Error;
use crate::processor::Processor;
use std::fmt::{Display, Formatter};
use std::marker::PhantomData;
use crate::Eol;

#[derive(Clone, Debug)]
pub struct NormalState;
#[derive(Clone, Debug)]
pub struct EscapedState;
#[derive(Clone, Debug)]
pub struct DirectiveState;
#[derive(Clone, Debug)]
pub struct FinishedState;

#[derive(Clone, Debug)]
pub struct State<S> {
    _state: PhantomData<S>,
}

#[derive(Clone, Debug)]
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
    pub fn new() -> StateEnum {
        StateEnum::Normal(State {
            _state: PhantomData,
        })
    }

    pub fn advance(self, processor: &mut Processor) -> Result<Self, Error> {
        match self {
            StateEnum::Normal(state) => state.advance(processor),
            StateEnum::Escaped(state) => state.advance(processor),
            StateEnum::Directive(state) => state.advance(processor),
            StateEnum::Finished(state) => state.advance(processor),
        }
    }
}

impl State<NormalState> {
    pub fn advance(self, processor: &mut Processor) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some(c) => match c {
                '\n' => {
                    processor.next_line(Eol::Lf)?;
                    Ok(StateEnum::new())
                }
                '\r' if processor.next_char_is('\n')? => {
                    processor.next_line(Eol::CrLf)?;
                    Ok(StateEnum::new())
                }
                '\r' => {
                    processor.next_line(Eol::Cr)?;
                    Ok(StateEnum::new())
                }
                '\\' => Ok(self.begin_escaped()),
                '{' if processor.next_char_is('{')? => {
                    processor.state_offset = processor.offset;
                    Ok(self.begin_directive())
                }
                _ => {
                    processor.next_column();
                    processor.process_char(c)?;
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
    pub fn advance(self, processor: &mut Processor) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some(c) => {
                processor.process_char(c)?;
                Ok(self.end_escape())
            }
            None => Err(Error::eof(processor)),
        }
    }

    pub fn end_escape(self) -> StateEnum {
        StateEnum::new()
    }
}

impl State<DirectiveState> {
    pub fn advance(self, processor: &mut Processor) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some('}') if processor.next_char_is('}')? => {
                let directive = processor
                    .state_data
                    .parse()
                    .map_err(|_| Error::invalid_directive(processor))?;
                processor.process_directive(&directive)
            }
            Some(c) if c != '\n' && c != '\r' => {
                processor.state_data.push(c);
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

impl State<FinishedState> {
    pub fn advance(&self, _processor: &mut Processor) -> Result<StateEnum, Error> {
        Err(Error::Finished)
    }
}
