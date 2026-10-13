mod directive;
pub mod error;
pub mod processor;
mod source_file;
mod state;
mod conditional;

#[cfg(test)]
mod tests {
    use std::io;
    use std::io::BufWriter;
    use crate::processor::Processor;

    #[test]
    fn it_works() {
        let mut processor = Processor::new("../data/example01/example01.in", BufWriter::new(io::stdout())).unwrap();
        processor.process_all().unwrap();
    }
}
