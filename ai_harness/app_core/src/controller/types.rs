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
    /// 0 for a chat of its own, 1 for a subagent row under its parent, and
    /// so on for a subagent's subagents.
    pub depth: usize,
    /// The chat this row sits under, None for a chat of its own. A drag
    /// only reorders rows that share it.
    pub parent: Option<String>,
    /// A block (zap, shell, websearch) is waiting for approval on this chat.
    pub pending: bool,
}

/// One entry in the tab row.
#[derive(Debug, Clone)]
pub struct TabEntry {
    pub id: String,
    pub name: String,
    pub is_active: bool,
    pub busy: bool,
    /// Resting and waiting on the user. A normal chat always is when it
    /// rests; a subagent that has just sent a deliberate reply is waiting on
    /// its parent instead, so its tab gets no red mark.
    pub awaiting_user: bool,
    /// True for a subagent's tab, so the row can draw it in the same
    /// blue-grey its sidebar row uses.
    pub is_subagent: bool,
    /// A block (zap, shell, websearch) is waiting for approval on this chat.
    pub pending: bool,
}
