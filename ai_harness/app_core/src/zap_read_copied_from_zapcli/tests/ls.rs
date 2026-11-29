use super::super::ls::{build_listing, run};
use super::testutil::scratch;
use std::path::Path;

#[test]
fn listing_has_header_and_sorted_names() {
    let target = Path::new("/tmp/list_test");
    let items = vec![
        ("alpha.txt".to_string(), false),
        ("beta_dir".to_string(), true),
    ];
    let text = build_listing(target, &items);
    assert_eq!(text, "=== /tmp/list_test ===\nalpha.txt\nbeta_dir/");
}

#[test]
fn run_reads_a_real_folder_and_marks_directories() {
    let dir = scratch("ls_run");
    std::fs::create_dir_all(dir.join("sub")).expect("mkdir");
    std::fs::write(dir.join("b.txt"), "x").expect("write");
    let text = run(&[dir.display().to_string()], &dir).expect("ls runs");
    assert_eq!(text, format!("=== {} ===\nb.txt\nsub/", dir.display()));
}

#[test]
fn a_missing_folder_is_an_error() {
    let dir = scratch("ls_miss");
    let gone = dir.join("gone");
    let err = run(&[gone.display().to_string()], &dir).unwrap_err();
    assert!(err.starts_with("ls:"), "got: {err}");
}
