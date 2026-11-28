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
    /// The reply was cut short by Stop. The partial text is in `reply`.
    #[serde(default)]
    pub interrupted: bool,
    /// Big pastes that go with this message. Each entry is the full pasted
    /// text. The UI shows one chip per entry; the API request prepends the
    /// bodies before the typed user text. Empty means the message had none.
    #[serde(default)]
    pub chips: Vec<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Chat {
    pub id: String,
    pub name: String,
    pub created_ms: u64,
    pub turns: Vec<Turn>,
    /// Exact shell commands the user has approved for auto-run in this
    /// particular chat. Empty means nothing is pre-approved.
    #[serde(default)]
    pub pre_approved: Vec<String>,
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
            pre_approved: Vec::new(),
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