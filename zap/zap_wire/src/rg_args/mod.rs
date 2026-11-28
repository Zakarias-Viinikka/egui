//! Ripgrep argument parsing and planning, shared by zapcli (pre-flight)
//! and zapgui (authoritative).
//!
//! Nothing the user types reaches rg's command line verbatim. Each token
//! becomes a whitelisted flag (long form), a pattern (--regexp=), or a
//! path (after --). That's what keeps --pre, -z, -L and --config-path
//! unreachable.
//!
//! Entry point: `plan`.

mod types;
mod flag_table;
mod parse_tokens;
mod decide_patterns_and_paths;
mod path_checks;
mod main_for_planning_ripgrep_args;

pub use main_for_planning_ripgrep_args::plan;
pub use types::{Mode, RgFlag, RgPlan};
