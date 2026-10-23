use anyhow::Result;
use clap::Parser;
use pdftp_lib::processor::Processor;

mod args;
use args::Args;

fn show_results(processor: &Processor) {
    eprintln!();
    eprintln!(
        "line {:?}, column {:?}",
        processor.source_file.line, processor.source_file.column
    );
    eprintln!("offset {:?}", processor.offset);
    let mut objects = processor.objects.values().collect::<Vec<_>>();
    objects.sort_by_key(|&obj| obj.obj_num);
    for obj in objects {
        eprintln!("{:?}", obj);
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    let mut processor = Processor::new(&args.input_filename, &args.output_filename, args.variable)?;
    processor.execute()?;
    show_results(&processor);
    Ok(())
}
