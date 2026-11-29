//! App logic lives here. UI lives in `every_page_ever`.
//!
//! Rule: nothing in this crate imports `eframe` or `egui`. If a function
//! needs to draw, it belongs in `every_page_ever` instead.

pub mod chat;
pub mod controller;
pub mod core;
pub mod deepseek;
pub mod settings;
pub mod storage;
pub mod reply;
pub mod zap_client;
pub mod zap_read_copied_from_zapcli;
pub mod shell;
