mod directive;
pub mod error;
pub mod processor;
mod source_file;
mod state;

#[cfg(test)]
mod tests {
    use crate::processor::Processor;

    #[test]
    fn it_works() {
        let mut processor = Processor::create("../data/example01/example01.in").unwrap();
        processor.process_all().unwrap();
    }
}
