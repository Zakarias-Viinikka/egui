//! Chat data types. A chat is an id, a name and an append-only list of turns.
use crate::reply::Reply;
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
    /// Which model backend this chat talks to. Older chat files have none,
    /// so they load as DeepSeek, which is what wrote them.
    #[serde(default)]
    pub provider: Provider,
    /// A block waiting for Approve or Deny. Saved with the chat so closing
    /// the app mid-decision doesn't throw the work away; on load it goes
    /// back in front of the user as if the model had just sent it.
    #[serde(default)]
    pub pending: Option<Reply>,
    /// Text the model wrote above the block marker.
    #[serde(default)]
    pub pending_header: Option<String>,
    /// Text the model wrote below the closing marker.
    #[serde(default)]
    pub pending_footer: Option<String>,
    /// Text typed in the chatbox at the moment of an approval. Appended to
    /// the result that approval sets off, so approving and saying something
    /// are not a choice.
    #[serde(default)]
    pub approval_note: String,
    /// Big pastes held alongside that text, so a paste made while the app was
    /// busy rides along with the next result too. Same shape as a turn's
    /// chips.
    #[serde(default)]
    pub approval_chips: Vec<String>,
    /// Index into `turns` where the context sent to the model starts. 0 means
    /// the whole chat. A Gemini chat sets it when it passes the handover
    /// turn count, so the request carries a note and the turns from here on
    /// instead of everything. The saved turns are untouched.
    #[serde(default)]
    pub handover_at: usize,
}
/// Which model backend a chat talks to. Stored on the chat, so a chat's
/// provider survives a restart and switching tabs can't change it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Provider {
    #[default]
    DeepSeek,
    Gemini,
}

impl Provider {
    /// The name shown in the settings window and above the chatbox.
    pub fn label(self) -> &'static str {
        match self {
            Provider::DeepSeek => "DeepSeek",
            Provider::Gemini => "Gemini",
        }
    }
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
            provider: Provider::DeepSeek,
            pending: None,
            pending_header: None,
            pending_footer: None,
            approval_note: String::new(),
            approval_chips: Vec::new(),
            handover_at: 0,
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