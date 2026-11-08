use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pdftp-cli-test-{}-{name}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn pdftp() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pdftp"))
}

#[test]
fn writes_new_output() {
    let output = test_dir("writes_new_output").join("example01.pdf");
    let _ = fs::remove_file(&output);
    let result = pdftp()
        .args(["-i", "../data/example01/example01.in", "-o"])
        .arg(&output)
        .args(["-v", "description=Test"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pdf = fs::read(&output).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.7\n"));
    assert!(pdf.windows(4).any(|w| w == b"Test"));
    // nothing is printed without --list
    assert_eq!(String::from_utf8_lossy(&result.stdout), "");
    assert_eq!(String::from_utf8_lossy(&result.stderr), "");
}

#[test]
fn lists_objects() {
    let output = test_dir("lists_objects").join("example01.pdf");
    let result = pdftp()
        .args(["-i", "../data/example01/example01.in", "-o"])
        .arg(&output)
        .args(["-v", "description=Test", "--list"])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8_lossy(&result.stdout),
        "1 0    offset 15      catalog\n\
         2 0    offset 78      pages\n\
         3 0    offset 159     page1\n\
         4 0    offset 271     font1\n\
         5 0    offset 343     font2\n\
         6 0    offset 413     page1_contents stream 34\n"
    );
    assert_eq!(String::from_utf8_lossy(&result.stderr), "");
}

#[test]
fn reports_errors() {
    let dir = test_dir("reports_errors");
    let input = dir.join("broken.in");
    let output = dir.join("broken.pdf");
    fs::write(&input, "{{object a}}\n{{var missing}}").unwrap();
    fs::write(&output, "keep").unwrap();
    let result = pdftp()
        .arg("-i")
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("broken.in:2:1: Variable not found: \"missing\""),
        "{stderr}"
    );
    assert_eq!(fs::read_to_string(&output).unwrap(), "keep");
}

#[test]
fn rejects_bad_arguments() {
    for args in [
        vec![],
        vec!["-i", "in.in"],
        vec!["-i", "in.in", "-o", "out.pdf", "-v", "novalue"],
    ] {
        let result = pdftp().args(&args).output().unwrap();
        assert!(!result.status.success(), "{args:?}");
    }
    let result = pdftp()
        .args(["-i", "missing.in", "-o", "out.pdf"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("No such file or directory"));
}
