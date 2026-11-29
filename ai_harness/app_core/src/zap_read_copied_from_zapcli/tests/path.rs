use super::super::path::{home_dir, resolve};
use std::path::{Path, PathBuf};

#[test]
fn relative_paths_join_the_cwd() {
    let cwd = Path::new("/tmp/scratch");
    assert_eq!(resolve("a.txt", cwd), PathBuf::from("/tmp/scratch/a.txt"));
    assert_eq!(resolve("/etc/hosts", cwd), PathBuf::from("/etc/hosts"));
}

#[test]
fn the_home_forms_expand() {
    let home = home_dir();
    let cwd = Path::new("/tmp/scratch");
    assert_eq!(resolve("~", cwd), home);
    assert_eq!(resolve("&HOME", cwd), home);
    assert_eq!(resolve("~/x", cwd), home.join("x"));
    assert_eq!(resolve("$HOME/x", cwd), home.join("x"));
    assert_eq!(resolve("&HOME/x", cwd), home.join("x"));
}
