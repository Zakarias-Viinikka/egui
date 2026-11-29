use super::super::head::{head_one, parse_args, run, truncate_line, MAX_LINE_CHARS};
use super::testutil::scratch;
use std::path::Path;

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn parse_accepts_three_shapes_of_n() {
    let want = vec!["f".to_string()];
    assert_eq!(
        parse_args(&args(&["-n", "3", "f"]), 10).expect("parse"),
        (3, want.clone())
    );
    assert_eq!(
        parse_args(&args(&["-n7", "f"]), 10).expect("parse"),
        (7, want.clone())
    );
    assert_eq!(
        parse_args(&args(&["-4", "f"]), 10).expect("parse"),
        (4, want)
    );
}

#[test]
fn parse_rejects_a_bad_number_and_an_unknown_flag() {
    let err = parse_args(&args(&["-n", "x"]), 10).unwrap_err();
    assert!(err.contains("bad number"), "got: {err}");
    let err = parse_args(&args(&["-n"]), 10).unwrap_err();
    assert!(err.contains("needs a number"), "got: {err}");
    let err = parse_args(&args(&["--all"]), 10).unwrap_err();
    assert!(err.contains("unsupported option"), "got: {err}");
}

#[test]
fn missing_file_is_an_error() {
    let err = run(&[], Path::new("/tmp")).unwrap_err();
    assert_eq!(err, "head: missing file");
}

#[test]
fn head_one_takes_the_first_lines() {
    let dir = scratch("head_one");
    let f = dir.join("f.txt");
    std::fs::write(&f, "a\nb\nc\n").expect("write");
    assert_eq!(
        head_one(&f, 2).expect("head_one"),
        vec!["a".to_string(), "b".to_string()]
    );
}

#[test]
fn head_one_refuses_a_directory_and_a_binary() {
    let dir = scratch("head_bad");
    let err = head_one(&dir, 2).unwrap_err();
    assert!(err.contains("is a directory"), "got: {err}");
    let bin = dir.join("bin.dat");
    std::fs::write(&bin, [0u8, 1, 2]).expect("write");
    let err = head_one(&bin, 2).unwrap_err();
    assert!(err.contains("binary file"), "got: {err}");
}

#[test]
fn a_long_line_is_cut_at_the_cap() {
    let long = "x".repeat(MAX_LINE_CHARS + 10);
    let cut = truncate_line(&long);
    assert_eq!(cut.chars().count(), MAX_LINE_CHARS + 3);
    assert!(cut.ends_with("..."));
}

#[test]
fn run_labels_each_file_when_given_more_than_one() {
    let dir = scratch("head_multi");
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, "one\n").expect("write");
    std::fs::write(&b, "two\n").expect("write");
    let text = run(&args(&[&a.display().to_string(), &b.display().to_string()]), &dir)
        .expect("head runs");
    assert_eq!(
        text,
        format!(
            "==> {} <==\none\n\n==> {} <==\ntwo",
            a.display(),
            b.display()
        )
    );
}
