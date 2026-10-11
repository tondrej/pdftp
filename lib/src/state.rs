use crate::directive::Directive;
use crate::error::Error;
use crate::processor::Processor;
use std::io::Read;
use std::marker::PhantomData;

#[derive(Clone)]
pub struct NormalState;
#[derive(Clone)]
pub struct EscapedState;
#[derive(Clone)]
pub struct DirectiveState;
#[derive(Clone)]
pub struct FinishedState;

#[derive(Clone)]
pub struct State<S> {
    _state: PhantomData<S>,
}

#[derive(Clone)]
pub enum StateEnum {
    Normal(State<NormalState>),
    Escaped(State<EscapedState>),
    Directive {
        state: State<DirectiveState>,
        data: String,
    },
    Finished(State<FinishedState>),
}

impl StateEnum {
    pub fn new() -> StateEnum {
        StateEnum::Normal(State {
            _state: PhantomData,
        })
    }

    pub fn advance<R: Read>(self, processor: &mut Processor<R>) -> Result<Self, Error> {
        match self {
            StateEnum::Normal(state) => state.advance(processor),
            StateEnum::Escaped(state) => state.advance(processor),
            StateEnum::Directive { state, data: _ } => state.advance(processor),
            StateEnum::Finished(state) => state.advance(processor),
        }
    }
}

impl State<NormalState> {
    pub fn advance<R: Read>(self, processor: &mut Processor<R>) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some(c) => match c {
                '\\' => Ok(self.begin_escaped()),
                '{' if processor.next_char_is('{')? => Ok(self.begin_directive()),
                _ => Ok(StateEnum::Normal(self.clone())),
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
        StateEnum::Directive {
            state: State {
                _state: PhantomData,
            },
            data: String::with_capacity(20),
        }
    }

    pub fn finished(self) -> StateEnum {
        StateEnum::Finished(State {
            _state: PhantomData,
        })
    }
}

impl State<EscapedState> {
    pub fn advance<R: Read>(self, processor: &mut Processor<R>) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some(_) => Ok(self.end_escape()),
            None => Err(Error::EOF),
        }
    }

    pub fn end_escape(self) -> StateEnum {
        StateEnum::Normal(State {
            _state: PhantomData,
        })
    }
}

impl State<DirectiveState> {
    pub fn advance<R: Read>(self, processor: &mut Processor<R>) -> Result<StateEnum, Error> {
        match processor.next_char()? {
            Some('}') if processor.next_char_is('}')? => {
                if let StateEnum::Directive { state: _, ref data } = processor.state
                    && let Some(directive) = Directive::from_string(data.as_str())
                {
                    processor.process_directive(directive)?;
                }
                Ok(self.end_directive())
            }
            Some(c) => {
                if let StateEnum::Directive {
                    state: _,
                    ref data,
                } = processor.state
                {
                    Ok(StateEnum::Directive {
                        state: self.clone(),
                        data: {
                            let mut data = data.clone();
                            data.push(c);
                            data
                        }
                    })
                } else {
                    Err(Error::InvalidDirective(
                        if let StateEnum::Directive { state: _, ref data } = processor.state {
                            data.clone()
                        } else {
                            String::new()
                        },
                    ))
                }
            }
            None => Err(Error::InvalidDirective(
                if let StateEnum::Directive { state: _, ref data } = processor.state {
                    data.clone()
                } else {
                    String::new()
                },
            )),
        }
    }

    pub fn end_directive(&self) -> StateEnum {
        StateEnum::Normal(State {
            _state: PhantomData,
        })
    }
}

impl State<FinishedState> {
    pub fn advance<R: Read>(&self, _processor: &mut Processor<R>) -> Result<StateEnum, Error> {
        Err(Error::Finished)
    }
}
