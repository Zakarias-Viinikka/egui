//! Copied from zapcli's command_router/core_commands/t.rs. The tree is
//! built as plain text: the header, then one line per entry.

use super::path::resolve;
use std::path::Path;

const COPY_CAP: usize = 5000;
const SKIP: &[&str] = &[
    "target", ".git", ".vscode", ".idea", "node_modules", "Cargo.lock",
    "pkg", "dist", "build", ".gradle", ".cxx", "captures",
    ".externalNativeBuild", "gradle", ".kotlin",
];

fn skipped(name: &str) -> bool {
    SKIP.contains(&name) || name.ends_with(".iml")
}

pub fn run(args: &[String], cwd: &Path) -> Result<String, String> {
    let (target, header) = match args.first() {
        None => (cwd.to_path_buf(), ".".to_string()),
        Some(s) => (resolve(s, cwd), s.clone()),
    };
    let hidden = zap_wire::hidden::HiddenSet::load();
    if let Some(msg) = hidden.refusal(&target) {
        return Err(msg);
    }
    if !target.is_dir() {
        return Err(format!("t: {}: not a directory", target.display()));
    }
    let mut text = String::new();
    text.push_str(&header);
    text.push('\n');
    let mut lines = 1usize;
    walk(&target, &hidden, "", &mut text, &mut lines);
    while text.ends_with('\n') {
        text.pop();
    }
    if lines > COPY_CAP {
        let dropped = lines - COPY_CAP;
        let mut capped = String::new();
        for (i, l) in text.lines().enumerate() {
            if i >= COPY_CAP {
                break;
            }
            capped.push_str(l);
            capped.push('\n');
        }
        capped.push_str(&format!("(+ {dropped} more not copied)\n"));
        while capped.ends_with('\n') {
            capped.pop();
        }
        return Ok(capped);
    }
    Ok(text)
}

fn walk(
    dir: &Path,
    hidden: &zap_wire::hidden::HiddenSet,
    prefix: &str,
    text: &mut String,
    lines: &mut usize,
) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut dirs: Vec<(String, std::path::PathBuf)> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if skipped(&name) {
            continue;
        }
        let full = dir.join(&name);
        if hidden.is_hidden(&full) {
            continue;
        }
        let ft = match e.file_type() {
            Ok(t) => t,
            Err(_) => continue,
        };
        if ft.is_dir() {
            dirs.push((name, full));
        } else {
            files.push(name);
        }
    }
    dirs.sort_by(|a, b| a.0.cmp(&b.0));
    files.sort();
    let total = dirs.len() + files.len();
    let mut i = 0;
    for (name, full) in &dirs {
        i += 1;
        let last = i == total;
        let branch = if last { "└── " } else { "├── " };
        let cont = if last { "    " } else { "│   " };
        text.push_str(&format!("{prefix}{branch}{name}"));
        text.push('\n');
        *lines += 1;
        let child_prefix = format!("{prefix}{cont}");
        walk(full, hidden, &child_prefix, text, lines);
    }
    for name in &files {
        i += 1;
        let last = i == total;
        let branch = if last { "└── " } else { "├── " };
        text.push_str(&format!("{prefix}{branch}{name}"));
        text.push('\n');
        *lines += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
