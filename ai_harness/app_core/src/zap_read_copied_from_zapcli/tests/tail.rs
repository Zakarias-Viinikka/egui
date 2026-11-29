use super::super::tail::{parse_args, run, tail_one, MAX_READ_BYTES};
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
fn missing_file_is_an_error() {
    let err = run(&[], Path::new("/tmp")).unwrap_err();
    assert_eq!(err, "tail: missing file");
}

#[test]
fn tail_one_takes_the_last_lines_with_or_without_a_final_newline() {
    let dir = scratch("tail_one");
    let with = dir.join("with.txt");
    let without = dir.join("without.txt");
    std::fs::write(&with, "a\nb\nc\n").expect("write");
    std::fs::write(&without, "a\nb\nc").expect("write");
    let want = vec!["b".to_string(), "c".to_string()];
    assert_eq!(tail_one(&with, 2).expect("tail_one"), want);
    assert_eq!(tail_one(&without, 2).expect("tail_one"), want);
}

#[test]
fn tail_one_refuses_a_directory_and_a_binary() {
    let dir = scratch("tail_bad");
    let err = tail_one(&dir, 2).unwrap_err();
    assert!(err.contains("is a directory"), "got: {err}");
    let bin = dir.join("bin.dat");
    std::fs::write(&bin, [0u8, 1, 2]).expect("write");
    let err = tail_one(&bin, 2).unwrap_err();
    assert!(err.contains("binary file"), "got: {err}");
}

#[test]
fn a_file_over_the_read_cap_is_refused_before_reading() {
    let dir = scratch("tail_big");
    let big = dir.join("big.txt");
    std::fs::write(&big, vec![b'a'; MAX_READ_BYTES as usize + 1]).expect("write");
    let err = tail_one(&big, 2).unwrap_err();
    assert!(err.contains("file too big"), "got: {err}");
}

#[test]
fn run_labels_each_file_when_given_more_than_one() {
    let dir = scratch("tail_multi");
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, "one\n").expect("write");
    std::fs::write(&b, "two\n").expect("write");
    let text = run(&args(&[&a.display().to_string(), &b.display().to_string()]), &dir)
        .expect("tail runs");
    assert_eq!(
        text,
        format!(
            "==> {} <==\none\n\n==> {} <==\ntwo",
            a.display(),
            b.display()
        )
    );
}
