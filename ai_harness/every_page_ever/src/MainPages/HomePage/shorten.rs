//! Cutting a chat name to the width the sidebar and tab row give it.

/// Longest chat name drawn before it is cut with an ellipsis.
const NAME_CHARS: usize = 22;

pub(super) fn shorten(name: &str) -> String {
    if name.chars().count() <= NAME_CHARS {
        return name.to_string();
    }
    let mut short: String = name.chars().take(NAME_CHARS - 1).collect();
    short.push('…');
    short
}
