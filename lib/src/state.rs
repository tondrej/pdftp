use crate::directive::Directive;
use crate::error::Error;
use crate::processor::Processor;
use std::fmt::{Display, Formatter};
use std::io::Write;
use std::marker::PhantomData;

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

    pub fn advance<W: Write>(self, processor: &mut Processor<W>) -> Result<Self, Error> {
        match self {
            StateEnum::Normal(state) => state.advance(processor),
            StateEnum::Escaped(state) => state.advance(processor),
            StateEnum::Directive(state) => state.advance(processor),
            StateEnum::Finished(state) => state.advance(processor),
        }
    }
}

impl State<NormalState> {
    pub fn advance<W: Write>(self, processor: &mut Processor<W>) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some(c) => match c {
                '\n' => {
                    processor.next_line()?;
                    processor.process_char(c)?;
                    Ok(StateEnum::new())
                }
                '\r' if processor.next_char_is('\n')? => {
                    processor.next_line()?;
                    processor.process_char('\r')?;
                    processor.process_char('\n')?;
                    Ok(StateEnum::new())
                }
                '\\' => Ok(self.begin_escaped()),
                '{' if processor.next_char_is('{')? => {
                    processor.state_offset = processor.offset;
                    Ok(self.begin_directive())
                }
                _ => {
                    processor.inc_column();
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
    pub fn advance<W: Write>(self, processor: &mut Processor<W>) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some(c) => {
                processor.process_char(c)?;
                Ok(self.end_escape())
            }
            None => Err(Error::EOF {
                source_file: processor.source_file.clone(),
            }),
        }
    }

    pub fn end_escape(self) -> StateEnum {
        StateEnum::new()
    }
}

impl State<DirectiveState> {
    pub fn advance<W: Write>(self, processor: &mut Processor<W>) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some('}') if processor.next_char_is('}')? => {
                if let Some(directive) = Directive::from_string(processor.state_data.as_str()) {
                    processor.process_directive(&directive)?;
                    Ok(self.end_directive())
                } else {
                    Err(Error::InvalidDirective {
                        source_file: processor.source_file.clone(),
                        directive: processor.state_data.clone(),
                    })
                }
            }
            Some(c) if c != '\n' && c != '\r' => {
                processor.state_data.push(c);
                Ok(StateEnum::Directive(State {
                    _state: PhantomData,
                }))
            }
            _ => Err(Error::InvalidDirective {
                source_file: processor.source_file.clone(),
                directive: processor.state_data.clone(),
            }),
        }
    }

    pub fn end_directive(&self) -> StateEnum {
        StateEnum::new()
    }
}

impl State<FinishedState> {
    pub fn advance<W: Write>(&self, _processor: &mut Processor<W>) -> Result<StateEnum, Error> {
        Err(Error::Finished)
    }
}
