use super::super::cat::run;
use super::testutil::scratch;
use std::path::Path;

#[test]
fn missing_file_is_an_error() {
    let err = run(&[], Path::new("/tmp")).unwrap_err();
    assert_eq!(err, "cat: missing file");
}

#[test]
fn a_comma_separated_line_reads_both_files() {
    let dir = scratch("cat_comma");
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, "first\n").expect("write a");
    std::fs::write(&b, "second\n").expect("write b");
    let arg = format!("{},{}", a.display(), b.display());
    let text = run(&[arg], &dir).expect("cat runs");
    assert_eq!(
        text,
        format!(
            "=== {} ===\nfirst\n\n=== {} ===\nsecond\n",
            a.display(),
            b.display()
        )
    );
}

#[test]
fn a_missing_file_lists_the_nearest_parent() {
    let dir = scratch("cat_miss");
    std::fs::write(dir.join("sibling.txt"), "x\n").expect("write");
    let missing = dir.join("nope").join("deeper.txt");
    let text = run(&[missing.display().to_string()], &dir).expect("cat runs");
    assert!(text.contains("failed copy."), "got: {text}");
    assert!(
        text.contains(&format!("nearest existing parent: {}", dir.display())),
        "got: {text}"
    );
    assert!(text.contains("sibling.txt"), "got: {text}");
}

#[test]
fn a_file_without_a_trailing_newline_still_ends_the_block() {
    let dir = scratch("cat_nonl");
    let f = dir.join("f.txt");
    std::fs::write(&f, "no newline").expect("write");
    let text = run(&[f.display().to_string()], &dir).expect("cat runs");
    assert_eq!(text, format!("=== {} ===\nno newline\n", f.display()));
}
