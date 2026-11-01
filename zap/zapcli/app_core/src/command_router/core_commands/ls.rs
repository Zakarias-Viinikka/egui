use super::super::{Line, Outcome, Session};
use crate::general_util::path_parsing::resolve;

/// Cap for the clipboard text. The scrollback shows every entry.
const COPY_CAP: usize = 1000;

pub fn run(args: &[&str], session: &Session) -> Outcome {
    let target = match args.first() {
        None => session.cwd.clone(),
        Some(s) => resolve(s, &session.cwd),
    };

    let hidden = zap_wire::hidden::HiddenSet::load();
    if let Some(msg) = hidden.refusal(&target) {
        return Outcome::Print(vec![Line::error(msg)]);
    }

    let entries = match std::fs::read_dir(&target) {
        Ok(e) => e,
        Err(e) => {
            return Outcome::Print(vec![Line::error(format!(
                "ls: {}: {}",
                target.display(),
                e
            ))]);
        }
    };

    let mut items: Vec<(String, bool)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let full = target.join(&name);
        if hidden.is_hidden(&full) {
            continue;
        }
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        items.push((name, is_dir));
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));

    let (lines, text) = build_listing(&target, &items);
    Outcome::PeekAndCopy { lines, text }
}

/// Build the scrollback lines (styled, skip_copy set so a later `copy` of
/// the scrollback doesn't repeat the listing) and the clipboard text
/// (header line, then one name per entry, capped at COPY_CAP).
pub fn build_listing(target: &std::path::Path, items: &[(String, bool)]) -> (Vec<Line>, String) {
    let mut lines: Vec<Line> = Vec::with_capacity(items.len());
    for (name, is_dir) in items {
        let mut line = if *is_dir {
            Line::folder(format!("{name}/"))
        } else {
            Line::normal(name.clone())
        };
        line.skip_copy = true;
        lines.push(line);
    }

    let mut text = format!("=== {} ===\n", target.display());
    let copied = items.len().min(COPY_CAP);
    for (name, is_dir) in &items[..copied] {
        text.push_str(name);
        if *is_dir {
            text.push('/');
        }
        text.push('\n');
    }
    if items.len() > COPY_CAP {
        text.push_str(&format!("(+ {} more not copied)\n", items.len() - COPY_CAP));
    }
    while text.ends_with('\n') {
        text.pop();
    }
    (lines, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[(&str, bool)]) -> Vec<(String, bool)> {
        names.iter().map(|(n, d)| (n.to_string(), *d)).collect()
    }

    #[test]
    fn listing_has_header_and_sorted_names() {
        let target = std::path::Path::new("/tmp/list_test");
        let it = items(&[
            ("alpha.txt", false),
            ("beta_dir", true),
            ("gamma.rs", false),
        ]);
        let (lines, text) = build_listing(target, &it);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "alpha.txt");
        assert_eq!(lines[1].text, "beta_dir/");
        assert_eq!(lines[2].text, "gamma.rs");
        assert!(lines.iter().all(|l| l.skip_copy));
        assert!(text.starts_with("=== /tmp/list_test ===\n"));
        let body: Vec<&str> = text.lines().skip(1).collect();
        assert_eq!(body, vec!["alpha.txt", "beta_dir/", "gamma.rs"]);
    }

    #[test]
    fn listing_caps_clipboard_at_1000_but_keeps_scrollback_uncapped() {
        let target = std::path::Path::new("/tmp/list_cap");
        let mut it: Vec<(String, bool)> = Vec::with_capacity(1500);
        for i in 0..1500 {
            it.push((format!("f{i:04}.txt"), false));
        }
        let (lines, text) = build_listing(target, &it);
        assert_eq!(lines.len(), 1500);
        let line_count = text.lines().count();
        assert_eq!(line_count, 1 + 1000 + 1); // header + 1000 names + summary
        assert!(text.ends_with("(+ 500 more not copied)"));
    }

    #[test]
    fn empty_folder_is_just_the_header() {
        let target = std::path::Path::new("/tmp/list_empty");
        let (lines, text) = build_listing(target, &[]);
        assert!(lines.is_empty());
        assert_eq!(text, "=== /tmp/list_empty ===");
    }
}
