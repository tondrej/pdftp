use std::io;
use std::io::BufWriter;
use anyhow::Result;
use clap::Parser;
use pdftp_lib::processor::Processor;

mod args;
use args::Args;

fn main() -> Result<()> {
    println!("current directory: {}", std::env::current_dir()?.display());
    let args = Args::parse();
    match args.output_filename {
        Some(_output_filename) => {
            /*
            let output = BufWriter::new(File::create(output_filename)?);
            let mut processor = Processor::new(&args.input_filename, output, args.variable);
            processor.execute()?;
            */
        }
        _ => {
            /*
                       let output = BufWriter::new(io::stdout());
                       let mut processor = Processor::new(&args.input_filename, output, args.variable);
                       processor.execute()?;
            */
        }
    };

    let mut processor = Processor::create(&args.input_filename, BufWriter::new(io::stdout()))?;
    processor.process_all()?;
    for source_file in processor.source_files {
        println!(
            "offset {:?}, line {:?}, column {:?}",
            source_file.offset, source_file.line, source_file.column
        );
    }
    println!("dst offset {:?}", processor.dst_offset);
    Ok(())
}
