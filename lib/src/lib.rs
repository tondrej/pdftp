mod conditional;
mod directive;
pub mod error;
mod obj;
pub mod processor;
mod source_file;
mod state;

type ObjNum = usize;
type GenNum = usize;

#[cfg(test)]
mod tests {
    use crate::processor::Processor;
    use std::io;
    use std::io::BufWriter;

    #[test]
    fn it_works() {
        let mut processor = Processor::new(
            "../data/example01/example01.in",
            BufWriter::new(io::stdout()),
            vec![].into(),
        )
        .unwrap();
        processor.execute().unwrap();
    }
}
