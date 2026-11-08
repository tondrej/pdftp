//! Complete PDFs.

mod common;

use common::{check_pdf, find, test_dir, try_run_bytes, try_run_bytes_file};
use pdftp_lib::processor::Processor;

#[test]
fn complete_pdfs() {
    let example01 = try_run_bytes_file(
        "../data/example01/example01.in",
        "complete_example01",
        &[("description", "Test")],
    );
    assert_eq!(check_pdf(&example01), Ok(6));
    let example02 = try_run_bytes_file("../data/example02/example02.in", "complete_example02", &[]);
    assert_eq!(check_pdf(&example02), Ok(11));

    let template = "{{header}}\n\
        {{object catalog}}<</Pages {{ref pages}}>>\nendobj\n\
        {{object pages}}<</Count 0>>\nendobj\n\
        {{object contents}}<</Length {{streamlen}}>>\n{{stream}}\nBT ET\n{{endstream}}\nendobj\n\
        {{xref}}\n{{trailer}}\n{{startxref}}\n%%EOF\n\
        {{object pages}}<</Count 1 /Kids [{{ref page}}]>>\nendobj\n\
        {{object page}}<</Contents {{ref contents}}>>\nendobj\n\
        {{xref}}\ntrailer <</Root {{ref catalog}} /Size {{trailersize}} /Prev {{prevxref}}>>\n\
        {{startxref}}\n%%EOF\n\
        {{object contents}}<</Length {{streamlen}}>>\n{{stream}}\nBT /F1 12 Tf ET\n{{endstream}}\nendobj\n\
        {{xref}}\n{{trailer}}\n{{startxref}}\n%%EOF\n";
    assert_eq!(
        check_pdf(&try_run_bytes("complete_incremental", template.as_bytes(), &[]).unwrap()),
        Ok(6)
    );
}

#[test]
fn check_pdf_detects_errors() {
    let good = try_run_bytes_file(
        "../data/example01/example01.in",
        "check_pdf_example01",
        &[("description", "Test")],
    );
    let replace = |from: &[u8], to: &[u8]| {
        let at = find(&good, from, 0).unwrap();
        [&good[..at], to, &good[at + from.len()..]].concat()
    };
    for (broken, error) in [
        (
            replace(b"0000000015 00000 n", b"0000000016 00000 n"),
            "xref entry 1 0 points at 16, not at its object",
        ),
        (
            replace(b"startxref\n", b"startxref\n1"),
            "startxref 1497 doesn't point at an xref",
        ),
        (
            replace(b"/Length 34", b"/Length 35"),
            "stream at 445 has /Length 35 but 34 bytes",
        ),
    ] {
        assert_eq!(check_pdf(&broken), Err(error.to_string()));
    }
}

#[test]
fn it_works() {
    let mut processor = Processor::new(
        "../data/example01/example01.in",
        test_dir().join("it_works.pdf"),
        [
            ("cat_ver".to_string(), "1.7".to_string()),
            ("description".to_string(), "Test".to_string()),
        ],
    )
    .unwrap();
    processor.execute().unwrap();
}
