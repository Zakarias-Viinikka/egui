use super::super::wc::run;
use super::testutil::scratch;
use std::path::Path;

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn no_flags_prints_all_three_columns() {
    let dir = scratch("wc_default");
    let f = dir.join("f.txt");
    std::fs::write(&f, "a b\nc\n").expect("write");
    let text = run(&args(&[&f.display().to_string()]), &dir).expect("wc runs");
    assert_eq!(text, format!("2 3 6 {}", f.display()));
}

#[test]
fn each_flag_picks_its_own_column() {
    let dir = scratch("wc_flags");
    let f = dir.join("f.txt");
    std::fs::write(&f, "a b\nc\n").expect("write");
    let path = f.display().to_string();
    let one = |flag: &str| run(&args(&[flag, &path]), &dir).expect("wc runs");
    assert_eq!(one("-l"), format!("2 {path}"));
    assert_eq!(one("-w"), format!("3 {path}"));
    assert_eq!(one("-c"), format!("6 {path}"));
    assert_eq!(run(&args(&["-l", "-c", &path]), &dir).expect("wc runs"), format!("2 6 {path}"));
}

#[test]
fn two_files_get_a_total_row() {
    let dir = scratch("wc_total");
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    std::fs::write(&a, "a b\n").expect("write");
    std::fs::write(&b, "c\n").expect("write");
    let text = run(&args(&[&a.display().to_string(), &b.display().to_string()]), &dir)
        .expect("wc runs");
    assert_eq!(
        text,
        format!("1 2 4 {}\n1 1 2 {}\n2 3 6 total", a.display(), b.display())
    );
}

#[test]
fn a_bad_flag_and_a_missing_file_are_errors() {
    let err = run(&args(&["-x", "/tmp/x"]), Path::new("/tmp")).unwrap_err();
    assert!(err.contains("unsupported option"), "got: {err}");
    let err = run(&[], Path::new("/tmp")).unwrap_err();
    assert_eq!(err, "wc: missing file");
}

#[test]
fn a_directory_is_an_error() {
    let dir = scratch("wc_dir");
    let err = run(&args(&[&dir.display().to_string()]), &dir).unwrap_err();
    assert!(err.contains("is a directory"), "got: {err}");
}
