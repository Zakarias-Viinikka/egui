//! Chat data types. A chat is an id, a name and an append-only list of turns.
use serde::{Deserialize, Serialize};
pub const DEFAULT_NAME: &str = "New chat";
/// One user message and the reply it got.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Turn {
    pub user: String,
    pub reply: String,
    /// The reply was a zap read the app ran without approval.
    #[serde(default)]
    pub auto: bool,
    /// The user message was written by the app, not typed. Holds a short label
    /// such as "zap error report".
    #[serde(default)]
    pub auto_sent: Option<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Chat {
    pub id: String,
    pub name: String,
    pub created_ms: u64,
    pub turns: Vec<Turn>,
}
impl Chat {
    pub fn new() -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        Self {
            id: format!("{:x}", now.as_nanos()),
            name: DEFAULT_NAME.to_string(),
            created_ms: now.as_millis() as u64,
            turns: Vec::new(),
        }
    }
}
/// What the sidebar needs. Deserializes straight from a chat file; the turns are ignored.
#[derive(Deserialize, Clone, Debug)]
pub struct ChatSummary {
    pub id: String,
    pub name: String,
    pub created_ms: u64,
}