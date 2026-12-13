//! The home page: sidebar, tab row, main pane with the reply and bottom
//! panel, right-hand turn list, and the windows it opens. Each module draws
//! one region; state.rs holds everything remembered between frames and
//! view.rs draws them in order.
pub mod state;
pub mod view;
pub mod windows;
pub mod tabs;
pub mod sidebar;
pub mod shortcuts;
pub mod chatbox;
pub mod bottom_panel;
pub mod reply_area;
pub mod reply_text;
pub mod held_note;
pub mod turn_list;
pub mod history;
pub mod pending;
pub mod shell_panels;
pub mod shorten;