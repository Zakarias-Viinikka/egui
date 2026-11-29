//! Path resolution copied from zapcli's
//! general_util/path_parsing.rs. Relative paths join the scratch folder.

use std::path::{Path, PathBuf};

pub fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/"))
}

/// `~`, `~/...`, `$HOME`, `&HOME` and their `/...` forms expand to $HOME.
/// Absolute paths pass through. Relative paths are joined against cwd.
pub fn resolve(path: &str, cwd: &Path) -> PathBuf {
    if path == "~" || path == "$HOME" || path == "&HOME" {
        return home_dir();
    }
    for prefix in ["~/", "$HOME/", "&HOME/"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            return home_dir().join(rest);
        }
    }
    let p = PathBuf::from(path);
    if p.is_absolute() {
        p
    } else {
        cwd.join(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_join_the_cwd() {
        let cwd = Path::new("/tmp/scratch");
        assert_eq!(resolve("a.txt", cwd), PathBuf::from("/tmp/scratch/a.txt"));
        assert_eq!(resolve("/etc/hosts", cwd), PathBuf::from("/etc/hosts"));
    }
}
