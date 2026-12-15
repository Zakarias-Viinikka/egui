//! Small view types the controller hands the UI.

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Idle,
    Streaming,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct SidebarEntry {
    pub id: String,
    pub name: String,
    pub is_current: bool,
}

/// One entry in the tab row.
#[derive(Debug, Clone)]
pub struct TabEntry {
    pub id: String,
    pub name: String,
    pub is_active: bool,
    pub busy: bool,
}

/// One subagent of the chat in front, as the card under the reply shows it.
#[derive(Debug, Clone)]
pub struct SubagentView {
    pub id: String,
    pub busy: bool,
    /// The subagent's last reply, memory and deliberate sections stripped.
    pub reply: String,
    /// What it said back to its parent, in order.
    pub deliberate: Vec<String>,
}
