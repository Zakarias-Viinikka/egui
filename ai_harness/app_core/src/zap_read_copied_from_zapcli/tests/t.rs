use super::super::t::{run, skipped};
use super::testutil::scratch;

#[test]
fn skip_list_covers_the_shell_t_excludes() {
    for name in [
        "target", ".git", ".vscode", ".idea", "node_modules", "Cargo.lock", "pkg", "dist",
        "build", ".gradle", ".cxx", "captures", ".externalNativeBuild", "gradle", ".kotlin",
    ] {
        assert!(skipped(name), "{name}");
    }
    assert!(skipped("foo.iml"));
    assert!(!skipped("src"));
}

#[test]
fn run_draws_a_real_tree() {
    let dir = scratch("t_run");
    std::fs::create_dir_all(dir.join("sub")).expect("mkdir");
    std::fs::write(dir.join("sub").join("x.txt"), "x").expect("write");
    std::fs::write(dir.join("y.txt"), "y").expect("write");
    let text = run(&[dir.display().to_string()], &dir).expect("t runs");
    assert_eq!(
        text,
        format!("{}\n├── sub\n│   └── x.txt\n└── y.txt", dir.display())
    );
}

#[test]
fn a_file_is_not_a_tree() {
    let dir = scratch("t_file");
    let f = dir.join("f.txt");
    std::fs::write(&f, "x").expect("write");
    let err = run(&[f.display().to_string()], &dir).unwrap_err();
    assert!(err.contains("not a directory"), "got: {err}");
}
