//! Xref tables, startxref and trailers.

mod common;

use common::{run, try_run};
use pdftp_lib::error::Error;

#[test]
fn undefined_object_xref_entry() {
    assert_eq!(
        run("undefined_object", "{{object a}}{{ref b}}\n{{xref}}", &[]),
        "1 0 obj2 0 R\nxref\n0 3\n\
        0000000002 65535 f \n\
        0000000000 00000 n \n\
        0000000000 65535 f "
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
        2 0 objB\n3 0 R\nxref\n0 1\n\
        0000000003 65535 f \n2 2\n\
        0000000060 00000 n \n\
        0000000000 65535 f \n4 9\n\
        1 0 objC\nxref\n1 1\n\
        0000000152 00000 n \n4 75"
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
fn freeobject() {
    let template = "{{object a}}A\n{{object 2 3}}B\n{{xref}}\n\
        {{freeobject a}}{{freeobject 2 3}}{{object c}}C\n{{xref}}\n\
        {{object a}}D\n{{xref}}";
    assert_eq!(
        run("freeobject", template, &[]),
        "1 0 objA\n2 3 objB\nxref\n0 3\n\
        0000000000 65535 f \n\
        0000000000 00000 n \n\
        0000000009 00003 n \n\
        3 0 objC\nxref\n0 4\n\
        0000000001 65535 f \n\
        0000000002 00001 f \n\
        0000000000 00004 f \n\
        0000000087 00000 n \n\
        1 0 objD\nxref\n0 2\n\
        0000000002 65535 f \n\
        0000000185 00000 n "
    );

    for (name, template, message) in [
        (
            "freeobject_undeclared_alias",
            "{{freeobject a}}",
            "Alias not found: \"a\"",
        ),
        (
            "freeobject_referenced",
            "{{ref a}}\n{{xref}}\n{{freeobject a}}",
            "Alias not found: \"a\"",
        ),
        (
            "freeobject_undeclared_id",
            "{{freeobject 3 0}}",
            "Object not found: 3, 0",
        ),
        (
            "freeobject_same_section",
            "{{object a}}\n{{freeobject a}}",
            "2:1: Invalid directive: \"freeobject a\"",
        ),
        (
            "freeobject_twice",
            "{{object a}}\n{{xref}}\n{{freeobject a}}\n{{freeobject a}}",
            "4:1: Invalid directive: \"freeobject a\"",
        ),
        (
            "freeobject_freed",
            "{{object a}}\n{{xref}}\n{{freeobject a}}\n{{xref}}\n{{freeobject a}}",
            "5:1: Invalid directive: \"freeobject a\"",
        ),
        (
            "freeobject_redeclared",
            "{{object a}}\n{{xref}}\n{{freeobject a}}\n{{object a}}",
            "4:1: Invalid directive: \"object a\"",
        ),
    ] {
        let error = try_run(name, template, &[]).unwrap_err().to_string();
        assert!(error.ends_with(message), "{name}: {error}");
    }
}

#[test]
fn free_list() {
    let template = "{{ref a}}{{object b}}{{ref c}}{{ref d}}\n{{xref}}\n%\n\
        {{object e}}\n{{xref}}\n%\n\
        {{freeobject b}}{{freeobject e}}{{ref f}}\n{{xref}}\n%";
    let output = run("free_list", template, &[]);
    let tables = output
        .split("xref\n")
        .skip(1)
        .map(|table| {
            table
                .lines()
                .take_while(|line| *line != "%")
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        tables,
        [
            vec![
                "0 5",
                "0000000001 65535 f ",
                "0000000003 65535 f ",
                "0000000005 00000 n ",
                "0000000004 65535 f ",
                "0000000000 65535 f ",
            ],
            vec!["5 1", "0000000134 00000 n "],
            vec![
                "0 1",
                "0000000002 65535 f ",
                "2 1",
                "0000000005 00001 f ",
                "5 2",
                "0000000006 00001 f ",
                "0000000001 65535 f ",
            ],
        ]
    );
}
