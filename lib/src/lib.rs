mod conditional;
mod directive;
pub mod error;
mod obj;
mod obj_handle;
pub mod processor;
mod source_file;
mod state;
mod version;

type ObjNum = usize;
type GenNum = usize;

#[derive(Debug, Copy, Clone)]
pub enum Eol {
    Cr,
    Lf,
    CrLf,
}

#[cfg(test)]
mod tests {
    use crate::processor::Processor;

    #[test]
    fn it_works() {
        let mut processor = Processor::new(
            "../data/example01/example01.in",
            "../data/example01/test_output.pdf",
            Some(vec![
                ("cat_ver".to_string(), "1.7".to_string()),
                ("description".to_string(), "Test".to_string()),
            ]),
        )
        .unwrap();
        processor.execute().unwrap();
    }
}
