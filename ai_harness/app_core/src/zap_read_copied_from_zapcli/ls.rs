//! Copied from zapcli's command_router/core_commands/ls.rs. The header
//! line and one name per entry, folders with a trailing slash. Drops the
//! Line styling.

use super::path::resolve;
use std::path::Path;

pub fn run(args: &[String], cwd: &Path) -> Result<String, String> {
    let target = match args.first() {
        None => cwd.to_path_buf(),
        Some(s) => resolve(s, cwd),
    };

    let hidden = zap_wire::hidden::HiddenSet::load();
    if let Some(msg) = hidden.refusal(&target) {
        return Err(msg);
    }

    let entries = match std::fs::read_dir(&target) {
        Ok(e) => e,
        Err(e) => return Err(format!("ls: {}: {}", target.display(), e)),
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

    Ok(build_listing(&target, &items))
}

/// Header line, then one name per entry. Copied from zapcli's
/// build_listing minus the scrollback lines and its clipboard cap: the
/// model gets the whole list.
fn build_listing(target: &Path, items: &[(String, bool)]) -> String {
    let mut text = format!("=== {} ===\n", target.display());
    for (name, is_dir) in items {
        text.push_str(name);
        if *is_dir {
            text.push('/');
        }
        text.push('\n');
    }
    while text.ends_with('\n') {
        text.pop();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
