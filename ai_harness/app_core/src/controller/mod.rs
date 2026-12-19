//! Controller: owns the tokio runtime, the open tabs, and the state the UI
//! reads about the tab in front.
//!
//! core.rs used to hold all of this. The split:
//! - controller_state.rs: the Controller struct and its constructor.
//! - session.rs: one open tab and everything about its work in flight.
//! - session_lookup.rs: finding a tab, and every getter the UI reads.
//! - types.rs: Status, SidebarEntry, TabEntry.
//! - pending_block.rs: the pending block and the held zap report.
//! - held_note.rs: the text and chips held to ride along with a result.
//! - main_for_*: one file per thing the user or a task starts.
//! - actions_on_*: small verbs on the current tab.
//! - poll/: what runs once per frame.

mod actions_on_error_stats;
mod actions_on_pre_approved_commands;
mod actions_on_settings;
mod actions_on_shell_output;
mod controller_state;
mod held_note;
mod main_for_context_handover;
mod main_for_handling_a_model_failure;
mod main_for_handling_pending_approvals;
mod main_for_managing_chats;
mod main_for_running_a_web_search;
mod main_for_running_a_zap_chain;
mod main_for_running_subagents;
mod main_for_sending_a_message_to_the_model;
mod main_for_stopping_current_work;
mod pending_block;
mod poll;
mod session;
mod session_lookup;
mod types;

pub use self::controller_state::Controller;
pub use self::session::Session;
pub use self::types::{SidebarEntry, Status, TabEntry};