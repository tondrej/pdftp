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
//! let mut processor = Processor::new("template.in", "output.pdf", Some(variables))?;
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
pub enum Eol {
    /// `\r`
    Cr,
    /// `\n`
    Lf,
    /// `\r\n`
    CrLf,
}

impl Eol {
    /// The bytes of the line break.
    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            Eol::Cr => b"\r",
            Eol::Lf => b"\n",
            Eol::CrLf => b"\r\n",
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::error::Error;
    use crate::processor::Processor;
    use std::collections::HashMap;
    use std::fs;
    use std::sync::Mutex;
    use std::thread::ThreadId;

    fn run(name: &str, template: &str, variables: &[(&str, &str)]) -> String {
        try_run(name, template, variables).unwrap()
    }

    fn try_run(name: &str, template: &str, variables: &[(&str, &str)]) -> Result<String, Error> {
        let output = try_run_bytes(name, template.as_bytes(), variables)?;
        Ok(String::from_utf8(output).unwrap())
    }

    fn try_run_bytes(
        name: &str,
        template: &[u8],
        variables: &[(&str, &str)],
    ) -> Result<Vec<u8>, Error> {
        // tests run in parallel and share the directory, so each name must belong to one test
        static NAMES: Mutex<Option<HashMap<String, ThreadId>>> = Mutex::new(None);
        let thread = std::thread::current().id();
        let owner = *NAMES
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .entry(name.to_string())
            .or_insert(thread);
        assert_eq!(
            owner, thread,
            "test file name {name:?} is used by another test"
        );

        let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join(format!("{name}.in"));
        let output = dir.join(format!("{name}.pdf"));
        fs::write(&input, template).unwrap();
        let variables = variables
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let mut processor = Processor::new(&input, &output, Some(variables))?;
        processor.execute()?;
        drop(processor);
        Ok(fs::read(&output)?)
    }

    #[test]
    fn else_branch() {
        let template = "{{if foo bar}}A{{else}}B{{endif}}";
        assert_eq!(run("else_undefined", template, &[]), "B");
        assert_eq!(run("else_other_value", template, &[("foo", "baz")]), "B");
        assert_eq!(run("else_same_value", template, &[("foo", "bar")]), "A");
        let template = "{{if foo}}A{{else}}B{{endif}}";
        assert_eq!(run("else_no_value_undefined", template, &[]), "B");
        assert_eq!(run("else_no_value_defined", template, &[("foo", "")]), "A");
    }

    #[test]
    fn nested_if() {
        let template = "{{if a}}{{if b}}x{{else}}w{{endif}}y{{else}}v{{endif}}z";
        assert_eq!(run("nested_none", template, &[]), "vz");
        assert_eq!(run("nested_a", template, &[("a", "")]), "wyz");
        assert_eq!(run("nested_ab", template, &[("a", ""), ("b", "")]), "xyz");
        assert_eq!(run("nested_b", template, &[("b", "")]), "vz");
    }

    #[test]
    fn variables_reset_between_passes() {
        let template = "{{object o}}<</Length {{streamlen}}>>{{stream}}\n\
            {{if foo}}AAAA{{endif}}{{def foo}}x\n{{endstream}}";
        assert_eq!(
            run("def_after_if", template, &[]),
            "1 0 obj<</Length 1>>stream\nx\nendstream"
        );
    }

    #[test]
    fn undefined_object_xref_entry() {
        assert_eq!(
            run("undefined_object", "{{object a}}{{ref b}}\n{{xref}}", &[]),
            "1 0 obj2 0 R\nxref\n0 3\n\
            0000000000 65535 f \n\
            0000000000 00000 n \n\
            0000000000 65535 f "
        );
    }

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
            Err(Error::InvalidDirective { source_file, .. }) if source_file.line == 3
        ));
        assert!(matches!(
            try_run("escape_eof", "abc\\", &[]),
            Err(Error::Eof { .. })
        ));
    }

    #[test]
    fn output_paths() {
        let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let input = dir.join("same_file.in");
        fs::write(&input, "data").unwrap();
        assert!(matches!(
            Processor::new(&input, &input, None),
            Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::AlreadyExists
        ));
        assert_eq!(fs::read_to_string(&input).unwrap(), "data");

        let output = dir.join("missing_input.pdf");
        fs::write(&output, "keep").unwrap();
        assert!(Processor::new(dir.join("missing.in"), &output, None).is_err());
        assert_eq!(fs::read_to_string(&output).unwrap(), "keep");

        let output = dir.join("failed_run.pdf");
        let temp = dir.join("failed_run.pdf.tmp");
        let input = dir.join("failed_run.in");
        for template in ["x{{var nope}}", "x{{object o}}{{streamlen}}"] {
            fs::write(&output, "keep").unwrap();
            fs::write(&input, template).unwrap();
            let mut processor = Processor::new(&input, &output, None).unwrap();
            assert!(processor.execute().is_err(), "{template}");
            drop(processor);
            assert_eq!(fs::read_to_string(&output).unwrap(), "keep", "{template}");
            assert!(!temp.exists(), "{template}");
        }

        fs::write(&input, "new").unwrap();
        let mut processor = Processor::new(&input, &output, None).unwrap();
        processor.execute().unwrap();
        drop(processor);
        assert_eq!(fs::read_to_string(&output).unwrap(), "new");
        assert!(!temp.exists());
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
    fn alias_and_explicit_object_number() {
        for (name, template) in [
            (
                "ref_alias_then_id",
                "{{ref pages}}\n{{object 1 0}}X\n{{object pages}}P",
            ),
            ("alias_then_id", "{{object a}}A\n{{object 1 0}}X"),
        ] {
            assert!(matches!(
                try_run(name, template, &[]),
                Err(Error::InvalidDirective { directive, .. }) if directive == "object 1 0"
            ));
        }
        assert_eq!(
            run("id_then_alias", "{{object 1 0}}X\n{{object a}}A", &[]),
            "1 0 objX\n2 0 objA"
        );
        for (name, template, directive) in [
            (
                "redefine_id_one_section",
                "{{object 1 0}}X\n{{object 1 0}}Y",
                "object 1 0",
            ),
            (
                "redefine_alias_one_section",
                "{{object a}}X\n{{object a}}Y",
                "object a",
            ),
        ] {
            let error = try_run(name, template, &[]).unwrap_err().to_string();
            assert!(
                error.ends_with(&format!(
                    "{name}.in:2:1: Invalid directive: \"{directive}\""
                )),
                "{error}"
            );
        }
        let xref = "xref\n0 2\n0000000000 65535 f \n0000000000 00000 n \n";
        assert_eq!(
            run(
                "redefine_id",
                "{{object 1 0}}X\n{{xref}}\n{{object 1 0}}Y",
                &[]
            ),
            format!("1 0 objX\n{xref}1 0 objY")
        );
        assert_eq!(
            run(
                "redefine_alias",
                "{{object a}}X\n{{xref}}\n{{object a}}Y\n{{ref 1 0}}",
                &[]
            ),
            format!("1 0 objX\n{xref}1 0 objY\n1 0 R")
        );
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
    fn unclosed_if() {
        for (name, template) in [
            ("unclosed_if", "a{{if x}}b"),
            ("unclosed_if_else", "a{{if x}}b{{else}}c"),
            ("unclosed_nested_if", "{{if x}}{{if y}}{{endif}}"),
        ] {
            assert!(
                matches!(try_run(name, template, &[]), Err(Error::Eof { .. })),
                "{name}"
            );
        }
    }

    #[test]
    fn error_positions() {
        let error =
            |name: &str, template: &str| try_run(name, template, &[]).unwrap_err().to_string();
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

    #[test]
    fn condition_decided_at_if() {
        let template = "{{if v}}{{else}}{{def v 1}}X{{endif}}";
        assert_eq!(run("def_in_else", template, &[]), "X");
        let template = "{{if x}}A{{undef x}}{{else}}B{{endif}}";
        assert_eq!(run("undef_in_if", template, &[("x", "1")]), "A");
        let template = "{{if x 1}}A{{def x 2}}B{{else}}C{{endif}}";
        assert_eq!(run("redef_in_if", template, &[("x", "1")]), "AB");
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
    fn xref_sections() {
        let template = "{{object a}}A\n{{xref}}\n{{trailersize}}\n\
            {{object b}}B\n{{ref c}}\n{{xref}}\n{{trailersize}} {{prevxref}}\n\
            {{object a}}C\n{{xref}}\n{{trailersize}} {{prevxref}}";
        assert_eq!(
            run("xref_sections", template, &[]),
            "1 0 objA\nxref\n0 2\n\
            0000000000 65535 f \n\
            0000000000 00000 n \n2\n\
            2 0 objB\n3 0 R\nxref\n2 2\n\
            0000000060 00000 n \n\
            0000000000 65535 f \n4 9\n\
            1 0 objC\nxref\n1 1\n\
            0000000128 00000 n \n4 75"
        );

        let template = "{{object catalog}}A\n{{xref}}\n{{trailer}}\n\
            {{object catalog}}B\n{{xref}}\n{{trailer}}";
        assert_eq!(
            run("xref_sections_trailer", template, &[]),
            "1 0 objA\nxref\n0 2\n\
            0000000000 65535 f \n\
            0000000000 00000 n \n\
            trailer <</Root 1 0 R /Size 2>>\n\
            1 0 objB\nxref\n1 1\n\
            0000000090 00000 n \n\
            trailer <</Root 1 0 R /Size 2 /Prev 9>>"
        );

        assert!(matches!(
            try_run("prevxref_first", "{{object a}}\n{{xref}}\n{{prevxref}}", &[]),
            Err(Error::InvalidDirective { directive, .. }) if directive == "prevxref"
        ));
    }

    #[test]
    fn object_numbers() {
        for (name, template) in [
            ("object_zero", "{{object 0 0}}"),
            ("ref_zero", "{{ref 0 0}}"),
            ("object_big_gen", "{{object 1 65536}}"),
            ("startxrefobj_big_gen", "{{startxrefobj 1 65536}}"),
        ] {
            assert!(
                matches!(
                    try_run(name, template, &[]),
                    Err(Error::InvalidDirective { .. })
                ),
                "{name}"
            );
        }
        assert_eq!(run("max_gen", "{{object 1 65535}}", &[]), "1 65535 obj");

        for (name, template) in [
            ("two_gens", "{{object 1 0}}A\n{{object 1 1}}B\n{{xref}}"),
            ("ref_other_gen", "{{object 1 0}}A\n{{ref 1 1}}\n{{xref}}"),
        ] {
            let error = try_run(name, template, &[]).unwrap_err().to_string();
            assert!(
                error.ends_with(&format!(
                    "{name}.in:3:1: Object 1 has generations 0 and 1 in one xref section"
                )),
                "{error}"
            );
        }
        let template = "{{object 1 0}}A\n{{xref}}\n{{object 1 1}}B\n{{xref}}";
        assert!(run("gen_next_section", template, &[]).ends_with("xref\n1 1\n0000000058 00001 n "));
    }

    #[test]
    fn alias_names() {
        for alias in ["a", "Z", "page1", "page_1-contents", "a-", "b_"] {
            let template =
                format!("{{{{object {alias}}}}}{{{{ref {alias}}}}}{{{{startxrefobj {alias}}}}}");
            assert_eq!(
                run("alias_valid", &template, &[]),
                "1 0 obj1 0 Rstartxref\n0\n",
                "{alias}"
            );
        }
        for alias in ["5", "1a", "_a", "-a", "a.b", "a/b", "\"a b\"", "ä", "aä"] {
            for tag in ["object", "ref", "startxrefobj"] {
                let template = format!("{{{{{tag} {alias}}}}}");
                assert!(
                    matches!(
                        try_run("alias_invalid", &template, &[]),
                        Err(Error::InvalidDirective { .. })
                    ),
                    "{template}"
                );
            }
        }
    }

    #[test]
    fn startxref_without_xref() {
        for (name, template, position) in [
            ("startxref_no_xref", "{{object a}}\n{{startxref}}", "2:1"),
            (
                "startxref_before_xref",
                "{{object a}}\n{{startxref}}\n{{xref}}",
                "2:1",
            ),
            (
                "startxref_before_section_xref",
                "{{object a}}\n{{xref}}\n{{startxref}}\n{{object b}}\n{{startxref}}\n{{xref}}",
                "5:1",
            ),
            (
                "startxref_new_ref_in_trailer",
                "{{object a}}\n{{xref}}\n<</Info {{ref info}}>>\n{{startxref}}",
                "4:1",
            ),
        ] {
            let error = try_run(name, template, &[]).unwrap_err().to_string();
            assert!(
                error.ends_with(&format!(
                    "{name}.in:{position}: Invalid directive: \"startxref\""
                )),
                "{error}"
            );
        }

        let template = "{{object a}}\n{{xref}}\n<</Root {{ref a}}>>\n{{startxref}}\n\
            {{object b}}\n{{xref}}\n{{startxref}}";
        assert!(run("startxref_sections", template, &[]).ends_with("startxref\n93"));
    }

    #[test]
    fn invalid_else() {
        for (name, template, position) in [
            (
                "double_else",
                "{{if x}}A{{else}}B{{else}}C{{endif}}",
                "1:19",
            ),
            (
                "double_else_skipped",
                "{{if x}}{{if y}}{{else}}{{else}}{{endif}}{{endif}}",
                "1:25",
            ),
            ("else_without_if", "A{{else}}", "1:2"),
        ] {
            let error = try_run(name, template, &[]).unwrap_err().to_string();
            assert!(
                error.ends_with(&format!(
                    "{name}.in:{position}: Invalid directive: \"else\""
                )),
                "{error}"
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
    fn undeclared_generation() {
        let template = "{{object 1 0}}A\n{{xref}}\n{{ref 1 1}}\n{{xref}}";
        let error = try_run("undeclared_generation", template, &[])
            .unwrap_err()
            .to_string();
        assert!(
            error.ends_with(
                "undeclared_generation.in:4:1: Object 1 1 is referenced but not declared, \
                while generation 0 is in use"
            ),
            "{error}"
        );

        let template = "{{object 1 0}}A\n{{xref}}\n{{ref 1 1}}\n{{object 1 1}}B\n{{xref}}";
        assert!(
            run("forward_generation", template, &[]).ends_with("xref\n1 1\n0000000064 00001 n ")
        );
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
        let mut processor = Processor::new(&input, &output, None).unwrap();
        processor.execute().unwrap();
        let first = fs::read(&output).unwrap();
        processor.execute().unwrap();
        assert_eq!(fs::read(&output).unwrap(), first);
        assert!(first.ends_with(b"<</Length 13>>stream\nstartxref\n98\nendstream\n"));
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

    fn test_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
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
    fn variables() {
        // def without a value keeps an existing value
        assert_eq!(run("def_keep", "{{def x 1}}{{def x}}{{var x}}", &[]), "1");
        assert_eq!(run("def_empty", "{{def y}}[{{var y}}]", &[]), "[]");
        assert_eq!(
            run("def_override", "{{def x 2}}{{var x}}", &[("x", "1")]),
            "2"
        );
        assert_eq!(run("cli_value", "{{var x}}", &[("x", "a b=c")]), "a b=c");
        for (name, template) in [
            ("undef_cli", "{{undef x}}{{var x}}"),
            ("undef_def", "{{def y 1}}{{undef y}}{{var y}}"),
            ("var_missing", "{{var y}}"),
        ] {
            assert!(
                matches!(
                    try_run(name, template, &[("x", "1")]),
                    Err(Error::VariableNotFound { .. })
                ),
                "{name}"
            );
        }
        // tags in a skipped branch aren't processed
        assert_eq!(
            run("var_skipped", "{{if no}}{{var nope}}{{endif}}x", &[]),
            "x"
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

    #[test]
    fn startxrefobj() {
        let template = "{{object a}}A\n{{object 2 0}}B\n{{startxrefobj a}}{{startxrefobj 2 0}}";
        assert_eq!(
            run("startxrefobj", template, &[]),
            "1 0 objA\n2 0 objB\nstartxref\n0\nstartxref\n9\n"
        );
        // before the object is declared
        for (name, template, message) in [
            (
                "startxrefobj_alias",
                "{{startxrefobj a}}",
                "Alias not found: \"a\"",
            ),
            (
                "startxrefobj_id",
                "{{startxrefobj 3 0}}",
                "Object not found: 3, 0",
            ),
            (
                "startxrefobj_ref",
                "{{ref a}}{{startxrefobj a}}",
                "Alias not found: \"a\"",
            ),
        ] {
            let error = try_run(name, template, &[]).unwrap_err().to_string();
            assert!(error.ends_with(message), "{error}");
        }
    }

    #[test]
    fn trailer() {
        let template = "{{object catalog}}\n{{object pages}}\n{{ref font}}\n{{xref}}\n\
            {{trailer}}\n{{trailersize}}";
        let output = run("trailer", template, &[]);
        assert!(
            output.ends_with("\ntrailer <</Root 1 0 R /Size 4>>\n4"),
            "{output}"
        );
        // the size counts objects so far, including ones only referenced
        assert_eq!(
            run("trailersize_ref", "{{ref a}}{{trailersize}}", &[]),
            "1 0 R2"
        );
        assert_eq!(run("trailersize_none", "{{trailersize}}", &[]), "1");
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

    fn find(data: &[u8], needle: &[u8], from: usize) -> Option<usize> {
        (from..=data.len().saturating_sub(needle.len())).find(|&i| data[i..].starts_with(needle))
    }

    fn number_at(data: &[u8], at: usize) -> Option<usize> {
        let rest = data.get(at..)?;
        let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        std::str::from_utf8(&rest[..digits]).ok()?.parse().ok()
    }

    /// Checks a finished PDF against itself: xref entries, startxref and /Prev offsets, and the
    /// /Length of every stream. Returns the number of in-use xref entries, or what is wrong.
    fn check_pdf(data: &[u8]) -> Result<usize, String> {
        let points_at = |offset: usize, expected: &[u8]| {
            data.get(offset..)
                .is_some_and(|rest| rest.starts_with(expected))
        };
        let mut in_use = 0;
        let mut at = 0;
        while let Some(xref) = find(data, b"xref", at) {
            at = xref + 4;
            if xref > 0 && data[xref - 1].is_ascii_alphabetic() {
                // the end of a startxref keyword
                continue;
            }
            let mut line = xref + 5;
            while data.get(line).is_some_and(u8::is_ascii_digit) {
                let subsection = || format!("xref subsection at {line}");
                let start = number_at(data, line).ok_or_else(subsection)?;
                let count_at = find(data, b" ", line).ok_or_else(subsection)? + 1;
                let count = number_at(data, count_at).ok_or_else(subsection)?;
                line = find(data, b"\n", count_at).ok_or_else(subsection)? + 1;
                for obj_num in start..start + count {
                    let entry = data
                        .get(line..line + 20)
                        .ok_or_else(|| format!("xref entry {obj_num} is cut off"))?;
                    if !(entry.ends_with(b" \n") || entry.ends_with(b"\r\n")) {
                        return Err(format!("xref entry {obj_num} isn't 20 bytes: {entry:?}"));
                    }
                    let invalid = || format!("xref entry {obj_num} is invalid: {entry:?}");
                    let offset = number_at(entry, 0).ok_or_else(invalid)?;
                    let gen_num = number_at(entry, 11).ok_or_else(invalid)?;
                    if entry[17] == b'n' {
                        if !points_at(offset, format!("{obj_num} {gen_num} obj").as_bytes()) {
                            return Err(format!(
                                "xref entry {obj_num} {gen_num} points at {offset}, not at its object"
                            ));
                        }
                        in_use += 1;
                    }
                    line += 20;
                }
            }
        }
        for keyword in ["startxref\n", "/Prev "] {
            let mut at = 0;
            while let Some(found) = find(data, keyword.as_bytes(), at) {
                at = found + keyword.len();
                let keyword = keyword.trim();
                let offset =
                    number_at(data, at).ok_or_else(|| format!("{keyword} without an offset"))?;
                if !points_at(offset, b"xref") {
                    return Err(format!("{keyword} {offset} doesn't point at an xref"));
                }
            }
        }
        let mut at = 0;
        while let Some(found) =
            find(data, b">>\nstream", at).or_else(|| find(data, b">>stream", at))
        {
            let keyword = find(data, b"stream", found).unwrap() + 6;
            let start = keyword
                + if data[keyword..].starts_with(b"\r\n") {
                    2
                } else {
                    1
                };
            let end = find(data, b"endstream", start)
                .ok_or_else(|| format!("stream at {start} without endstream"))?;
            let eol = [b"\r\n", &b"\n"[..], b"\r"]
                .iter()
                .find(|eol| data[..end].ends_with(eol))
                .map_or(0, |eol| eol.len());
            let length = (end - start).saturating_sub(eol);
            let declared = (0..found)
                .rev()
                .find(|&i| data[i..].starts_with(b"/Length "))
                .and_then(|i| number_at(data, i + 8))
                .ok_or_else(|| format!("stream at {start} without /Length"))?;
            if declared != length {
                return Err(format!(
                    "stream at {start} has /Length {declared} but {length} bytes"
                ));
            }
            at = end;
        }
        Ok(in_use)
    }

    #[test]
    fn complete_pdfs() {
        let example01 = try_run_bytes_file(
            "../data/example01/example01.in",
            "complete_example01",
            &[("description", "Test")],
        );
        assert_eq!(check_pdf(&example01), Ok(6));
        let example02 =
            try_run_bytes_file("../data/example02/example02.in", "complete_example02", &[]);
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

    fn try_run_bytes_file(input: &str, name: &str, variables: &[(&str, &str)]) -> Vec<u8> {
        let output = test_dir().join(format!("{name}.pdf"));
        let variables = variables
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let mut processor = Processor::new(input, &output, Some(variables)).unwrap();
        processor.execute().unwrap();
        drop(processor);
        fs::read(&output).unwrap()
    }

    #[test]
    fn it_works() {
        let mut processor = Processor::new(
            "../data/example01/example01.in",
            "../data/example01/test_output.pdf",
            Some(vec![
                ("cat_ver".to_string(), "1.7".to_string()),
                ("description".to_string(), "Test".to_string()),
            ]),
        )
        .unwrap();
        processor.execute().unwrap();
    }
}
