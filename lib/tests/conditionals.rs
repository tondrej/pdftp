//! {{if}}, {{else}}, {{endif}} and variables.

mod common;

use common::{run, try_run};
use pdftp_lib::error::Error;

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
fn condition_decided_at_if() {
    let template = "{{if v}}{{else}}{{def v 1}}X{{endif}}";
    assert_eq!(run("def_in_else", template, &[]), "X");
    let template = "{{if x}}A{{undef x}}{{else}}B{{endif}}";
    assert_eq!(run("undef_in_if", template, &[("x", "1")]), "A");
    let template = "{{if x 1}}A{{def x 2}}B{{else}}C{{endif}}";
    assert_eq!(run("redef_in_if", template, &[("x", "1")]), "AB");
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
fn variables_reset_between_passes() {
    let template = "{{object o}}<</Length {{streamlen}}>>{{stream}}\n\
        {{if foo}}AAAA{{endif}}{{def foo}}x\n{{endstream}}";
    assert_eq!(
        run("def_after_if", template, &[]),
        "1 0 obj<</Length 1>>stream\nx\nendstream"
    );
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
