use super::super::{Line, Outcome, Session};
use crate::general_util::path_parsing::resolve;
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

pub fn run(args: &[&str], session: &Session) -> Outcome {
    let (target, header) = match args.first() {
        None => (session.cwd.clone(), ".".to_string()),
        Some(s) => (resolve(s, &session.cwd), (*s).to_string()),
    };
    let hidden = zap_wire::hidden::HiddenSet::load();
    if let Some(msg) = hidden.refusal(&target) {
        return Outcome::Print(vec![Line::error(msg)]);
    }
    if !target.is_dir() {
        return Outcome::Print(vec![Line::error(format!(
            "t: {}: not a directory",
            target.display()
        ))]);
    }
    let mut lines: Vec<Line> = Vec::new();
    let mut text = String::new();
    let mut header_line = Line::folder(header.clone());
    header_line.skip_copy = true;
    lines.push(header_line);
    text.push_str(&header);
    text.push('\n');
    walk(&target, &hidden, "", &mut lines, &mut text);
    while text.ends_with('\n') { text.pop(); }
    if lines.len() > COPY_CAP {
        let dropped = lines.len() - COPY_CAP;
        lines.truncate(COPY_CAP);
        let mut l = Line::cli(format!("(+ {dropped} more not shown)"));
        l.skip_copy = true;
        lines.push(l);
        let mut capped = String::new();
        for (i, l) in text.lines().enumerate() {
            if i >= COPY_CAP { break; }
            capped.push_str(l);
            capped.push('\n');
        }
        capped.push_str(&format!("(+ {dropped} more not copied)\n"));
        while capped.ends_with('\n') { capped.pop(); }
        return Outcome::PeekAndCopy { lines, text: capped };
    }
    Outcome::PeekAndCopy { lines, text }
}

fn walk(
    dir: &Path,
    hidden: &zap_wire::hidden::HiddenSet,
    prefix: &str,
    lines: &mut Vec<Line>,
    text: &mut String,
) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut dirs: Vec<(String, std::path::PathBuf)> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if skipped(&name) { continue; }
        let full = dir.join(&name);
        if hidden.is_hidden(&full) { continue; }
        let ft = match e.file_type() { Ok(t) => t, Err(_) => continue };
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
        let line_text = format!("{prefix}{branch}{name}");
        let mut l = Line::folder(line_text.clone());
        l.skip_copy = true;
        lines.push(l);
        text.push_str(&line_text);
        text.push('\n');
        let child_prefix = format!("{prefix}{cont}");
        walk(full, hidden, &child_prefix, lines, text);
    }
    for name in &files {
        i += 1;
        let last = i == total;
        let branch = if last { "└── " } else { "├── " };
        let line_text = format!("{prefix}{branch}{name}");
        let mut l = Line::normal(line_text.clone());
        l.skip_copy = true;
        lines.push(l);
        text.push_str(&line_text);
        text.push('\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skip_list_covers_the_shell_t_excludes() {
        for name in [
            "target", ".git", ".vscode", ".idea", "node_modules",
            "Cargo.lock", "pkg", "dist", "build", ".gradle", ".cxx",
            "captures", ".externalNativeBuild", "gradle", ".kotlin",
        ] {
            assert!(skipped(name), "{name}");
        }
        assert!(skipped("foo.iml"));
        assert!(!skipped("src"));
        assert!(!skipped("main.rs"));
        assert!(!skipped("src_target"));
    }
}
