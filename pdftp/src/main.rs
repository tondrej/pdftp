use anyhow::Result;
use clap::Parser;
use pdftp_lib::processor::Processor;
use std::path::PathBuf;

mod args;
use args::Args;

fn show_results(processor: &Processor) {
    eprintln!();
    let mut objects = processor.objects().collect::<Vec<_>>();
    objects.sort_by_key(|&obj| obj.obj_num);
    for obj in objects {
        eprintln!("{:?}", obj);
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    let input_filename = PathBuf::from(args.input_filename).canonicalize()?;
    let output_filename = PathBuf::from(args.output_filename).canonicalize()?;
    let mut processor = Processor::new(input_filename, output_filename, args.variable)?;
    processor.execute()?;
    show_results(&processor);
    Ok(())
}
