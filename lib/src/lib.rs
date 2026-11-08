//! Expands a hand-written PDF template into a PDF file.
//!
//! A template is PDF source with `{{tag}}` placeholders for everything that depends on byte
//! offsets: object declarations and references, xref tables, `startxref` values and stream
//! lengths. The [`processor::Processor`] reads the template twice. The first pass measures
//! offsets and stream lengths without writing anything, the second writes the output using
//! them. The tags are described in the README.
//!
//! ```no_run
//! use pdftp_lib::processor::Processor;
//!
//! let variables = vec![("title".to_string(), "Test".to_string())];
//! let mut processor = Processor::new("template.in", "output.pdf", variables)?;
//! processor.execute()?;
//! # Ok::<(), pdftp_lib::error::Error>(())
//! ```

mod alias;
mod byte_reader;
mod conditional;
mod directive;
pub mod error;
mod obj;
mod obj_handle;
mod parse_error;
pub mod processor;
mod sections;
mod source_file;
mod state;
mod version;

/// A PDF object number.
type ObjNum = usize;
/// A PDF generation number, at most 65535.
type GenNum = usize;

/// A line break in a template.
#[derive(Debug, Copy, Clone)]
pub(crate) enum Eol {
    /// `\r`
    Cr,
    /// `\n`
    Lf,
    /// `\r\n`
    CrLf,
}

impl Eol {
    /// The bytes of the line break.
    pub(crate) fn as_bytes(self) -> &'static [u8] {
        match self {
            Eol::Cr => b"\r",
            Eol::Lf => b"\n",
            Eol::CrLf => b"\r\n",
        }
    }
}
