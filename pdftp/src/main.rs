use anyhow::Result;
use clap::Parser;
use pdftp_lib::processor::Processor;

mod args;
use args::Args;

fn main() -> Result<()> {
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

    let mut processor = Processor::new(&args.input_filename, std::io::stdout().lock(), args.variable)?;
    processor.execute()?;

    eprintln!();
    eprintln!(
        "line {:?}, column {:?}",
        processor.source_file().line, processor.source_file().column
    );
    eprintln!("offset {:?}", processor.offset);
    let mut objects = processor.objects.values().collect::<Vec<_>>();
    objects.sort_by(|&obj1, &obj2| obj1.obj_num.cmp(&obj2.obj_num));
    for obj in objects {
        eprintln!("{:?}", obj);
    }

    Ok(())
}
