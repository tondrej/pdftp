//! Object numbers and aliases.

mod common;

use common::{run, try_run};
use pdftp_lib::error::Error;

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
    assert!(run("forward_generation", template, &[]).ends_with("xref\n1 1\n0000000064 00001 n "));
}
