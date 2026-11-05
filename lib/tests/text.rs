//! Template text: escapes, tag words, bytes and error positions.

mod common;

use common::{run, try_run, try_run_bytes};
use pdftp_lib::error::Error;
use std::fs;

#[test]
fn escapes() {
    assert_eq!(run("escape_lf", "<<\\\n   /A 1>>", &[]), "<</A 1>>");
    assert_eq!(run("escape_crlf", "<<\\\r\n   /A 1>>", &[]), "<</A 1>>");
    assert_eq!(run("escape_cr", "<<\\\r   /A 1>>", &[]), "<</A 1>>");
    assert_eq!(run("escape_tabs", "<<\\\n\t \t/A 1>>", &[]), "<</A 1>>");
    assert_eq!(
        run("escape_chars", "(a\\(b\\) \\\\ \\{{x}})", &[]),
        "(a(b) \\ {{x}})"
    );
    assert!(matches!(
        try_run("escape_line_count", "a\\\nb\n{{bogus}}", &[]),
        Err(Error::InvalidDirective { source_file, .. }) if source_file.position.line == 3
    ));
    assert!(matches!(
        try_run("escape_eof", "abc\\", &[]),
        Err(Error::Eof { .. })
    ));
}

#[test]
fn tag_words() {
    assert_eq!(
        run("tag_tabs", "{{def\tx\t1}}{{object\ta}}{{var x}}", &[]),
        "1 0 obj1"
    );
    assert_eq!(
        run(
            "tag_quoted_def",
            "{{def title \"Hello  World\"}}{{var title}}",
            &[]
        ),
        "Hello  World"
    );
    let template = "{{if title \"Hello World\"}}yes{{else}}no{{endif}}";
    assert_eq!(
        run("tag_quoted_if", template, &[("title", "Hello World")]),
        "yes"
    );
    assert_eq!(
        run("tag_quoted_if_other", template, &[("title", "Hello")]),
        "no"
    );
    assert_eq!(
        run(
            "tag_quoted_escapes",
            "{{def q \"say \\\"hi\\\" \\\\ ok\"}}{{var q}}",
            &[]
        ),
        "say \"hi\" \\ ok"
    );
    assert_eq!(
        run("tag_quoted_empty", "{{def e \"\"}}[{{var e}}]", &[]),
        "[]"
    );

    let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("tag quoted part.in"), "x").unwrap();
    assert_eq!(
        run(
            "tag_quoted_include",
            "{{include \"tag quoted part.in\"}}",
            &[]
        ),
        "x"
    );

    for (name, template) in [
        ("tag_unterminated", "{{def x \"abc}}"),
        ("tag_text_after_quote", "{{def x \"a\"b}}"),
        ("tag_quote_in_word", "{{def x a\"b}}"),
        ("tag_trailing_backslash", "{{def x \"a\\}}"),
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
fn binary_bytes() {
    let template = b"%\xe2\xe3\xcf\xd3\n(caf\xe9) (\xff\xfe\x80)\n{{object a}}<</Length {{streamlen}}>>{{stream}}\n\x00\xe9\xff\n{{endstream}}";
    assert_eq!(
        try_run_bytes("binary_bytes", template, &[]).unwrap(),
        b"%\xe2\xe3\xcf\xd3\n(caf\xe9) (\xff\xfe\x80)\n1 0 obj<</Length 3>>stream\n\x00\xe9\xff\nendstream"
    );
    assert_eq!(
        run("utf8_text", "(café ✓) {{def t \"čaj ✓\"}}{{var t}}", &[]),
        "(café ✓) čaj ✓"
    );
    assert!(matches!(
        try_run_bytes("latin1_in_tag", b"{{def t \"caf\xe9\"}}", &[]),
        Err(Error::InvalidDirective { .. })
    ));
    let error = try_run("utf8_column", "é✓{{bogus}}", &[])
        .unwrap_err()
        .to_string();
    assert!(
        error.ends_with("utf8_column.in:1:3: Invalid directive: \"bogus\""),
        "{error}"
    );
}

#[test]
fn header() {
    assert_eq!(
        try_run_bytes("header_default", b"{{header}}\n", &[]).unwrap(),
        b"%PDF-1.7\n%\xa0\xf2\xa4\xf4\n"
    );
    assert_eq!(
        try_run_bytes("header_version", b"{{header 2.0}}", &[]).unwrap(),
        b"%PDF-2.0\n%\xa0\xf2\xa4\xf4"
    );
    assert!(matches!(
        try_run("header_invalid", "{{header 1.7.1}}", &[]),
        Err(Error::InvalidDirective { .. })
    ));
}

#[test]
fn malformed_tags() {
    for (name, template, expected) in [
        (
            "tag_open_at_eof",
            "ab{{object a",
            "1:3: Invalid directive: \"object a\"",
        ),
        (
            "tag_line_break",
            "{{object\na}}",
            "1:1: Invalid directive: \"object\"",
        ),
        (
            "tag_unknown",
            "{{bogus}}",
            "1:1: Invalid directive: \"bogus\"",
        ),
        (
            "tag_unknown_skipped",
            "{{if no}}{{bogus}}{{endif}}",
            "1:10: Invalid directive: \"bogus\"",
        ),
    ] {
        let error = try_run(name, template, &[]).unwrap_err().to_string();
        assert!(error.ends_with(&format!("{name}.in:{expected}")), "{error}");
    }
    // single braces and a lone closing pair are text
    assert_eq!(
        run("tag_braces", "<{a}> {{ref a}}} }}", &[]),
        "<{a}> 1 0 R} }}"
    );
}

#[test]
fn error_positions() {
    let error = |name: &str, template: &str| try_run(name, template, &[]).unwrap_err().to_string();
    for (name, template, expected) in [
        (
            "pos_first",
            "{{bogus}}",
            "1:1: Invalid directive: \"bogus\"",
        ),
        (
            "pos_text",
            "abc {{bogus}}",
            "1:5: Invalid directive: \"bogus\"",
        ),
        (
            "pos_tag",
            "{{def x 1}} {{bogus}}",
            "1:13: Invalid directive: \"bogus\"",
        ),
        (
            "pos_lf",
            "a\nb\n  {{bogus}}",
            "3:3: Invalid directive: \"bogus\"",
        ),
        (
            "pos_crlf",
            "a\r\nb\r\n  {{bogus}}",
            "3:3: Invalid directive: \"bogus\"",
        ),
        (
            "pos_continued",
            "<< \\\n  /A 1 {{bogus}}",
            "2:8: Invalid directive: \"bogus\"",
        ),
        (
            "pos_escapes",
            "\\(x\\) {{bogus}}",
            "1:7: Invalid directive: \"bogus\"",
        ),
        (
            "pos_var",
            "ab {{var nope}}",
            "1:4: Variable not found: \"nope\"",
        ),
        ("pos_escape_eof", "abc\\", "1:5: Unexpected end of file"),
        (
            "pos_unclosed_if",
            "a{{if x}}b",
            "1:11: Unexpected end of file",
        ),
        (
            "pos_no_catalog",
            "{{object a}}\n{{xref}}\n{{trailer}}",
            "3:1: Catalog not found",
        ),
    ] {
        let error = error(name, template);
        assert!(error.ends_with(&format!("{name}.in:{expected}")), "{error}");
    }

    let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("pos_part.in"), "x\n {{bogus}}").unwrap();
    let error = error("pos_include", "a\n{{include pos_part.in}}");
    assert!(
        error.ends_with("pos_part.in:2:2: Invalid directive: \"bogus\""),
        "{error}"
    );
    // the position in the including file continues after the include
    fs::write(dir.join("pos_part_ok.in"), "x\ny\n").unwrap();
    let template = "a\n{{include pos_part_ok.in}}\nb {{bogus}}";
    let after = try_run("pos_after_include", template, &[])
        .unwrap_err()
        .to_string();
    assert!(
        after.ends_with("pos_after_include.in:3:3: Invalid directive: \"bogus\""),
        "{after}"
    );
}
