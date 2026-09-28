use std::fs::File;
use std::io;
use std::io::{BufReader, Read};
use char_reader::CharReader;
use crate::error::Error;

pub mod error;

pub struct Processor<R: Read> {
    reader: CharReader<R>,
    offset: usize,
    line: usize,
    column: usize,
}

type CharFn<R> = fn(&mut Processor<R>, c: char) -> Result<Option<char>, Error>;

impl<R: Read> Processor<R> {
    pub fn new(reader: CharReader<R>) -> Self {
        Self{
            reader,
            offset: 0,
            line: 0,
            column: 0,
        }
    }

    pub fn skip_while(&mut self, f: impl Fn(&char) -> bool) -> Result<Option<char>, Error> {
        let mut result: Option<char>;
        loop {
            result = self.next_char()?;
            match result {
                Some(c) => {
                    if !f(&c) {
                        break;
                    }
                }
                None => break,
            }
        }
        Ok(result)
    }

    fn process_char(&mut self, c: char) -> Result<Option<char>, Error> {
        match c {
            '\\' => {
                self.offset += 1;
                return Ok(self.reader.next_char()?);
            }
            '\n' => {
                self.offset += 1;
                self.line += 1;
                self.column = 0;
                return Ok(self.reader.next_char()?);
            },
            '\r' => {
                match self.reader.peek_char()? {
                    Some('\n') => {
                        self.offset += 2;
                        self.line += 1;
                        self.column = 0;
                        return Ok(self.reader.next_char()?);
                    },
                    Some(_) => {},
                    None => return Err(Error::Io(io::Error::from(io::ErrorKind::UnexpectedEof))),
                }
                self.offset += 1;
                self.line += 1;
                self.column = 0;
            },
            _ => {
                self.offset += 1;
                self.column += 1;
            },
        }
        Ok(Some(c))
    }

    fn next_char(&mut self) -> Result<Option<char>, Error> {
        match self.reader.next_char()? {
            Some(c) => Ok(self.process_char(c)?),
            None => Ok(None),
        }
    }

    pub fn dummy(&mut self) -> Result<(), Error> {
        loop {
            match self.next_char()? {
                Some('{') => {

                },
                Some(c) => {},
                None => break,
            }
        }
        Ok(())
    }
}

pub fn dummy(input_file_name: &str) -> Result<String, Error> {
    let mut reader = BufReader::new(File::open(input_file_name)?);
    let mut reader = CharReader::new(reader);
    let mut processor = Processor::new(reader);
    processor.dummy()?;
    println!("offset {:?}, line {:?}, column {:?}", processor.offset, processor.line, processor.column);
    Ok(input_file_name.to_string())
}

#[cfg(test)]
mod tests {
    use crate::{dummy};

    #[test]
    fn it_works() {
        dummy("../data/example01/example01.in").unwrap();
    }
}
