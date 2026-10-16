use anyhow::Result;
use clap::Parser;
use pdftp_lib::processor::Processor;
use std::fs::File;
use std::io::{BufWriter, Write};

mod args;
use args::Args;

fn show_results<W: Write>(processor: &Processor<W>) {
    eprintln!();
    eprintln!(
        "line {:?}, column {:?}",
        processor.source_file().line,
        processor.source_file().column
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
    match args.output_filename {
        Some(output_filename) => {
            let output = BufWriter::new(File::create(output_filename)?);
            let mut processor = Processor::new(&args.input_filename, output, args.variable)?;
            processor.execute()?;
            show_results(&processor);
        }
        None => {
            let output = std::io::stdout().lock();
            let mut processor = Processor::new(&args.input_filename, output, args.variable)?;
            processor.execute()?;
            show_results(&processor);
        }
    };
    Ok(())
}
