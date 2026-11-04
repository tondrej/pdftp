//! Command line tool expanding a PDF template into a PDF file. See the README for the tags.

use anyhow::Result;
use clap::Parser;
use pdftp_lib::processor::Processor;

mod args;
use args::Args;

/// Lists the objects of the output on stderr, sorted by object number.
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
    let mut processor = Processor::new(args.input_filename, args.output_filename, args.variable)?;
    processor.execute()?;
    show_results(&processor);
    Ok(())
}
