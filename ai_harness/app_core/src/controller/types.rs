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
