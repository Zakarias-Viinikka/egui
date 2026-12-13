//! Controller: owns the tokio runtime, the open tabs, and the state the UI
//! reads about the tab in front.

mod core;
mod main_for_managing_chats;
mod main_for_sending_a_message_to_the_model;
mod main_for_handling_pending_approvals;
mod main_for_running_a_zap_chain;
mod main_for_running_a_web_search;
mod main_for_stopping_current_work;
mod actions_on_shell_output;
mod actions_on_settings;
mod actions_on_pre_approved_commands;
mod poll;

pub use self::core::{Controller, Session, SidebarEntry, Status, TabEntry};