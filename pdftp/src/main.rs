//! Command line tool expanding a PDF template into a PDF file. See the README for the tags.

use anyhow::Result;
use clap::Parser;
use pdftp_lib::processor::Processor;
use std::io;
use std::io::Write;

mod args;
use args::Args;

/// Lists the objects of the output on stdout, sorted by object number: the object and
/// generation number, the offset or `free` for an object that is only referenced, the alias
/// and the stream length.
fn list_objects(processor: &Processor) -> io::Result<()> {
    let mut objects = processor.objects().collect::<Vec<_>>();
    objects.sort_by_key(|obj| obj.id);
    let mut out = io::stdout().lock();
    for obj in objects {
        let location = match obj.offset {
            Some(offset) => format!("offset {offset}"),
            None => "free".to_string(),
        };
        let alias = obj
            .alias
            .as_ref()
            .map(|alias| format!(" {alias}"))
            .unwrap_or_default();
        let stream = obj
            .stream_len
            .map(|stream_len| format!(" stream {stream_len}"))
            .unwrap_or_default();
        let line = format!("{:<6} {location:<14}{alias}{stream}", obj.id.to_string());
        writeln!(out, "{}", line.trim_end())?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    let mut processor = Processor::new(args.input_filename, args.output_filename, args.variable)?;
    processor.execute()?;
    if args.list {
        list_objects(&processor)?;
    }
    Ok(())
}
