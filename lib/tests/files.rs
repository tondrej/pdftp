//! Includes and output files.

mod common;

use common::{run, test_dir, try_run, try_run_bytes};
use pdftp_lib::error::Error;
use pdftp_lib::processor::Processor;
use std::fs;

#[test]
fn output_paths() {
    let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();

    let input = dir.join("same_file.in");
    fs::write(&input, "data").unwrap();
    assert!(matches!(
        Processor::new(&input, &input, []),
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::AlreadyExists
    ));
    assert_eq!(fs::read_to_string(&input).unwrap(), "data");

    let output = dir.join("missing_input.pdf");
    fs::write(&output, "keep").unwrap();
    assert!(Processor::new(dir.join("missing.in"), &output, []).is_err());
    assert_eq!(fs::read_to_string(&output).unwrap(), "keep");

    let output = dir.join("failed_run.pdf");
    let temp = dir.join("failed_run.pdf.tmp");
    let input = dir.join("failed_run.in");
    for template in ["x{{var nope}}", "x{{object o}}{{streamlen}}"] {
        fs::write(&output, "keep").unwrap();
        fs::write(&input, template).unwrap();
        let mut processor = Processor::new(&input, &output, []).unwrap();
        assert!(processor.execute().is_err(), "{template}");
        drop(processor);
        assert_eq!(fs::read_to_string(&output).unwrap(), "keep", "{template}");
        assert!(!temp.exists(), "{template}");
    }

    fs::write(&input, "new").unwrap();
    let mut processor = Processor::new(&input, &output, []).unwrap();
    processor.execute().unwrap();
    drop(processor);
    assert_eq!(fs::read_to_string(&output).unwrap(), "new");
    assert!(!temp.exists());
}

#[test]
fn existing_temp_files() {
    let dir = test_dir();

    // a template with the name of the temporary file
    let output = dir.join("temp_template.pdf");
    let input = dir.join("temp_template.pdf.tmp");
    fs::write(&input, "{{object a}}A").unwrap();
    let mut processor = Processor::new(&input, &output, []).unwrap();
    processor.execute().unwrap();
    drop(processor);
    assert_eq!(fs::read_to_string(&input).unwrap(), "{{object a}}A");
    assert_eq!(fs::read_to_string(&output).unwrap(), "1 0 objA");
    assert!(!dir.join("temp_template.pdf.1.tmp").exists());

    // included files with the names of the temporary files
    let output = dir.join("temp_include.pdf");
    let input = dir.join("temp_include.in");
    let include = dir.join("temp_include.pdf.tmp");
    let include1 = dir.join("temp_include.pdf.1.tmp");
    fs::write(&include, "a").unwrap();
    fs::write(&include1, "b").unwrap();
    for template in [
        "{{include temp_include.pdf.tmp}}{{include temp_include.pdf.1.tmp}}",
        "{{var nope}}",
    ] {
        fs::write(&input, template).unwrap();
        let mut processor = Processor::new(&input, &output, []).unwrap();
        let result = processor.execute();
        drop(processor);
        assert_eq!(
            result.is_ok(),
            template.starts_with("{{include"),
            "{template}"
        );
        assert_eq!(fs::read_to_string(&include).unwrap(), "a", "{template}");
        assert_eq!(fs::read_to_string(&include1).unwrap(), "b", "{template}");
        assert!(!dir.join("temp_include.pdf.2.tmp").exists(), "{template}");
    }
    assert_eq!(fs::read_to_string(&output).unwrap(), "ab");
}

#[test]
fn include_cycle() {
    let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    assert!(matches!(
        try_run("include_self", "{{include include_self.in}}", &[]),
        Err(Error::InvalidDirective { directive, .. }) if directive == "include include_self.in"
    ));
    fs::write(
        dir.join("include_cycle_b.in"),
        "{{include include_cycle_a.in}}",
    )
    .unwrap();
    assert!(matches!(
        try_run("include_cycle_a", "{{include include_cycle_b.in}}", &[]),
        Err(Error::InvalidDirective { directive, .. }) if directive == "include include_cycle_a.in"
    ));
    fs::write(dir.join("include_twice_part.in"), "x").unwrap();
    assert_eq!(
        run(
            "include_twice",
            "{{include include_twice_part.in}}{{include include_twice_part.in}}",
            &[]
        ),
        "xx"
    );
}

#[test]
fn includeraw() {
    let dir = test_dir().join("includeraw");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("raw.dat"), b"\x00\xff{{var x}}\\\r\n").unwrap();
    let template = b"{{object a}}<</Length {{streamlen}}>>{{stream}}\n\
        {{includeraw includeraw/raw.dat}}\n{{endstream}}";
    assert_eq!(
        try_run_bytes("includeraw", template, &[]).unwrap(),
        b"1 0 obj<</Length 14>>stream\n\x00\xff{{var x}}\\\r\n\nendstream"
    );
    assert!(matches!(
        try_run("includeraw_missing", "{{includeraw missing.dat}}", &[]),
        Err(Error::Io(_))
    ));
    assert_eq!(
        run(
            "includeraw_skipped",
            "{{if no}}{{includeraw missing.dat}}{{endif}}x",
            &[]
        ),
        "x"
    );
}

#[test]
fn include() {
    let dir = test_dir().join("include_nested");
    fs::create_dir_all(dir.join("sub")).unwrap();
    // paths are relative to the including file
    fs::write(dir.join("sub/part.in"), "[{{include leaf.in}}]{{def x 1}}").unwrap();
    fs::write(dir.join("sub/leaf.in"), "leaf{{endif}}").unwrap();
    let template = "{{if yes}}{{include include_nested/sub/part.in}}{{var x}}";
    assert_eq!(run("include_nested", template, &[("yes", "")]), "[leaf]1");
    assert!(matches!(
        try_run("include_missing", "{{include missing.in}}", &[]),
        Err(Error::Io(_))
    ));
    assert_eq!(
        run(
            "include_skipped",
            "{{if no}}{{include missing.in}}{{endif}}x",
            &[]
        ),
        "x"
    );
}
