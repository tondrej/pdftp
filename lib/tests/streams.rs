//! Stream lengths.

mod common;

use common::{run, try_run};
use pdftp_lib::error::Error;
use pdftp_lib::processor::Processor;
use std::fs;

#[test]
fn stream_length() {
    let stream = |data: &str| {
        format!(
            "{{{{object o}}}}<</Length {{{{streamlen}}}}>>{{{{stream}}}}\n{data}{{{{endstream}}}}"
        )
    };
    assert_eq!(
        run("stream_eol", &stream("ab\r\n"), &[]),
        "1 0 obj<</Length 2>>stream\nab\r\nendstream"
    );
    assert_eq!(
        run("stream_no_eol", &stream("ab\ncd"), &[]),
        "1 0 obj<</Length 5>>stream\nab\ncdendstream"
    );
    assert_eq!(
        run("stream_var", &stream("ab\n{{var v}}"), &[("v", "x")]),
        "1 0 obj<</Length 4>>stream\nab\nxendstream"
    );
    assert_eq!(
        run("stream_skipped_eol", &stream("abc{{if x}}\n{{endif}}"), &[]),
        "1 0 obj<</Length 3>>stream\nabcendstream"
    );
}

#[test]
fn streamlen_without_stream() {
    let template = "{{object o}}<</Length {{streamlen}}>>\nstream\nabc\nendstream";
    assert!(matches!(
        try_run("streamlen_without_stream", template, &[]),
        Err(Error::InvalidDirective { directive, .. }) if directive == "streamlen"
    ));
}

#[test]
fn redefined_stream_length() {
    let stream = |handle: &str, data: &str| {
        format!(
            "{{{{object {handle}}}}}<</Length {{{{streamlen}}}}>>{{{{stream}}}}\n{data}\n{{{{endstream}}}}\n"
        )
    };
    for handle in ["1 0", "a"] {
        let template = stream(handle, "abc") + "{{xref}}\n" + &stream(handle, "abcdefgh");
        assert_eq!(
            run("redefined_stream", &template, &[]),
            "1 0 obj<</Length 3>>stream\nabc\nendstream\n\
            xref\n0 2\n0000000000 65535 f \n0000000000 00000 n \n\
            1 0 obj<</Length 8>>stream\nabcdefgh\nendstream\n"
        );
    }
    let template =
        "{{if no}}".to_string() + &stream("1 0", "x") + "{{endif}}" + &stream("1 0", "abcd");
    assert_eq!(
        run("skipped_stream", &template, &[]),
        "1 0 obj<</Length 4>>stream\nabcd\nendstream\n"
    );
}

#[test]
fn stream_line_breaks() {
    for (name, template, expected) in [
        (
            "stream_cr",
            "{{object a}}<</Length {{streamlen}}>>{{stream}}\rab\r{{endstream}}",
            "1 0 obj<</Length 2>>stream\rab\rendstream",
        ),
        (
            "stream_keyword_no_eol",
            "{{object a}}<</Length {{streamlen}}>>{{stream}}ab\n{{endstream}}",
            "1 0 obj<</Length 2>>streamab\nendstream",
        ),
        (
            "stream_empty",
            "{{object a}}<</Length {{streamlen}}>>{{stream}}\n{{endstream}}",
            "1 0 obj<</Length 0>>stream\nendstream",
        ),
    ] {
        assert_eq!(run(name, template, &[]), expected, "{name}");
    }
    for (name, template) in [
        ("stream_outside_object", "{{stream}}"),
        ("endstream_outside_object", "{{endstream}}"),
    ] {
        assert!(
            matches!(
                try_run(name, template, &[]),
                Err(Error::InvalidDirective { .. })
            ),
            "{name}"
        );
    }
}

#[test]
fn offset_inside_stream() {
    // object b ends up right below or above offset 100, so a wrong measuring pass offset
    // has a different number of digits
    for (name, dictionary, filler, expected) in [
        ("inner_explicit_length", "<</Length 40>>", 18, "98"),
        (
            "inner_one_streamlen",
            "<</Length {{streamlen}}>>",
            20,
            "100",
        ),
        (
            "inner_two_streamlens",
            "<</Length {{streamlen}} /L {{streamlen}}>>",
            14,
            "100",
        ),
    ] {
        let template = format!(
            "{{{{object a}}}}{dictionary}{{{{stream}}}}\n{}\n{{{{endstream}}}}\n{}\n\
            {{{{object b}}}}\n{{{{object c}}}}<</Length {{{{streamlen}}}}>>{{{{stream}}}}\n\
            {{{{startxrefobj b}}}}{{{{endstream}}}}\n",
            "x".repeat(40),
            "y".repeat(filler)
        );
        let data = format!("startxref\n{expected}\n");
        assert!(
            run(name, &template, &[]).ends_with(&format!(
                "3 0 obj<</Length {}>>stream\n{data}endstream\n",
                data.len()
            )),
            "{name}"
        );
    }
}

#[test]
fn execute_twice() {
    let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("execute_twice.in");
    let output = dir.join("execute_twice.pdf");
    let template = "{{object a}}<</Length {{streamlen}}>>{{stream}}\n".to_string()
        + &"x".repeat(40)
        + "\n{{endstream}}\n"
        + &"y".repeat(18)
        + "\n{{object b}}\n{{object c}}<</Length {{streamlen}}>>{{stream}}\n\
        {{startxrefobj b}}{{endstream}}\n";
    fs::write(&input, template).unwrap();
    let mut processor = Processor::new(&input, &output, []).unwrap();
    processor.execute().unwrap();
    let first = fs::read(&output).unwrap();
    processor.execute().unwrap();
    assert_eq!(fs::read(&output).unwrap(), first);
    assert!(first.ends_with(b"<</Length 13>>stream\nstartxref\n98\nendstream\n"));
}
