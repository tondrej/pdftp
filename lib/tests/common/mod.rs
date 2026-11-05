//! Helpers shared by the integration tests.

#![allow(dead_code)]

use pdftp_lib::error::Error;
use pdftp_lib::processor::Processor;
use std::collections::HashMap;
use std::fs;
use std::sync::Mutex;
use std::thread::ThreadId;

pub fn run(name: &str, template: &str, variables: &[(&str, &str)]) -> String {
    try_run(name, template, variables).unwrap()
}

pub fn try_run(name: &str, template: &str, variables: &[(&str, &str)]) -> Result<String, Error> {
    let output = try_run_bytes(name, template.as_bytes(), variables)?;
    Ok(String::from_utf8(output).unwrap())
}

pub fn try_run_bytes(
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
        .collect::<Vec<_>>();
    let mut processor = Processor::new(&input, &output, variables)?;
    processor.execute()?;
    drop(processor);
    Ok(fs::read(&output)?)
}

pub fn test_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pdftp-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn try_run_bytes_file(input: &str, name: &str, variables: &[(&str, &str)]) -> Vec<u8> {
    let output = test_dir().join(format!("{name}.pdf"));
    let variables = variables
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect::<Vec<_>>();
    let mut processor = Processor::new(input, &output, variables).unwrap();
    processor.execute().unwrap();
    drop(processor);
    fs::read(&output).unwrap()
}

pub fn find(data: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    (from..=data.len().saturating_sub(needle.len())).find(|&i| data[i..].starts_with(needle))
}

pub fn number_at(data: &[u8], at: usize) -> Option<usize> {
    let rest = data.get(at..)?;
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    std::str::from_utf8(&rest[..digits]).ok()?.parse().ok()
}

/// Checks a finished PDF against itself: xref entries, startxref and /Prev offsets, and the
/// /Length of every stream. Returns the number of in-use xref entries, or what is wrong.
pub fn check_pdf(data: &[u8]) -> Result<usize, String> {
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
    while let Some(found) = find(data, b">>\nstream", at).or_else(|| find(data, b">>stream", at)) {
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
