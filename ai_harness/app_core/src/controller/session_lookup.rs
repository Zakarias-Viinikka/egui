//! Finding a tab, and the getters the UI reads the front tab through.

use crate::chat::Turn;
use crate::deepseek;
use crate::reply::Reply;

use super::controller_state::Controller;
use super::session::Session;
use super::types::{Status, TabEntry};

impl Controller {
    /// A tab or a subagent with this chat id.
    pub(crate) fn session(&self, id: &str) -> Option<&Session> {
        self.sessions
            .iter()
            .chain(self.subagents.iter())
            .find(|s| s.id() == id)
    }

    pub(crate) fn session_mut(&mut self, id: &str) -> Option<&mut Session> {
        self.sessions
            .iter_mut()
            .chain(self.subagents.iter_mut())
            .find(|s| s.id() == id)
    }

    /// Whether this chat is a subagent of another one.
    pub(crate) fn is_subagent_chat(&self, id: &str) -> bool {
        self.session(id)
            .is_some_and(|s| s.chat.parent.is_some())
    }

    /// The chat at the top of this chat's tree: the chat itself for a
    /// top-level chat, the root ancestor for a subagent. Used to pick the
    /// memory file a chat tree shares.
    pub(crate) fn root_chat_id(&self, id: &str) -> String {
        let mut current = id.to_string();
        for _ in 0..32 {
            let parent = match self.session(&current) {
                Some(s) => s.chat.parent.clone(),
                None => match crate::storage::load(&current) {
                    Ok(c) => c.parent,
                    Err(e) => {
                        crate::log::note(
                            "root_chat_id",
                            &format!("could not load chat {current}: {e}"),
                        );
                        None
                    }
                },
            };
            match parent {
                Some(p) => current = p,
                None => break,
            }
        }
        current
    }

    /// Runs `f` against one session. `None` when no tab has that id, which
    /// a stream that outlived its tab can produce.
    pub(crate) fn with_session<R>(
        &mut self,
        id: &str,
        f: impl FnOnce(&mut Session) -> R,
    ) -> Option<R> {
        self.session_mut(id).map(f)
    }

    pub(crate) fn active_index(&self) -> Option<usize> {
        let id = self.active.as_deref()?;
        self.sessions.iter().position(|s| s.id() == id)
    }

    pub fn active_session(&self) -> Option<&Session> {
        self.sessions.get(self.active_index()?)
    }

    pub(crate) fn active_session_mut(&mut self) -> Option<&mut Session> {
        let index = self.active_index()?;
        self.sessions.get_mut(index)
    }

    pub fn active_chat_id(&self) -> Option<&str> {
        self.active.as_deref()
    }

    pub fn tabs(&self) -> Vec<TabEntry> {
        self.sessions
            .iter()
            .map(|s| {
                let busy = s.is_busy();
                TabEntry {
                    id: s.chat.id.clone(),
                    name: s.chat.name.clone(),
                    is_active: self.active.as_deref() == Some(s.chat.id.as_str()),
                    busy,
                    // A chat waiting on a subagent is waiting on work, not
                    // on the user, so its tab takes no red mark.
                    awaiting_user: !busy
                        && !subagent_waiting_on_parent(s)
                        && !self.is_awaiting_subagent(&s.chat.id)
                        && !self.subagent_awaiting.iter().any(|(_, c)| c == &s.chat.id),
                    is_subagent: s.chat.parent.is_some(),
                    pending: s.chat.pending.is_some(),
                }
            })
            .collect()
    }


    // ---- what the UI reads about the tab in front ----

    pub fn status(&self) -> Status {
        self.active_session()
            .map(|s| s.status.clone())
            .unwrap_or(Status::Idle)
    }

    pub fn reply(&self) -> &str {
        self.active_session().map(|s| s.reply.as_str()).unwrap_or("")
    }

    pub fn last_user_message(&self) -> &str {
        self.active_session()
            .map(|s| s.last_user_message.as_str())
            .unwrap_or("")
    }

    pub fn shell_running(&self) -> bool {
        self.active_session().is_some_and(|s| s.shell_running)
    }

    pub fn shell_output(&self) -> Option<&str> {
        self.active_session()
            .and_then(|s| s.shell_output.as_deref())
    }

    pub fn zap_running(&self) -> bool {
        self.active_session().is_some_and(|s| s.zap_running)
    }

    pub fn web_search_running(&self) -> bool {
        self.active_session().is_some_and(|s| s.search_running)
    }

    pub fn thinking(&self) -> &str {
        self.active_session()
            .map(|s| s.thinking.as_str())
            .unwrap_or("")
    }

    pub fn thinking_full(&self) -> &str {
        self.active_session()
            .map(|s| s.thinking_full.as_str())
            .unwrap_or("")
    }

    pub fn thinking_done(&self) -> bool {
        self.active_session().is_some_and(|s| s.thinking_done)
    }

    /// How long the reasoning has been going, or took once it ended. None
    /// while no reasoning has arrived.
    pub fn thinking_elapsed(&self) -> Option<std::time::Duration> {
        let session = self.active_session()?;
        if session.thinking_done {
            session.thinking_time
        } else {
            session.thinking_started.map(|started| started.elapsed())
        }
    }

    pub fn has_chat(&self) -> bool {
        self.active.is_some()
    }

    /// True while anything is running on any tab.
    pub fn any_busy(&self) -> bool {
        self.sessions
            .iter()
            .chain(self.subagents.iter())
            .any(|s| s.is_busy())
    }

    /// True while this particular chat has work in flight, whether or not
    /// its tab is the one in front.
    pub fn chat_busy(&self, id: &str) -> bool {
        self.session(id).is_some_and(|s| s.is_busy())
    }

    pub fn is_busy(&self) -> bool {
        self.active_session().is_some_and(|s| s.is_busy())
    }

    pub fn turns(&self) -> &[Turn] {
        self.active_session()
            .map(|s| s.chat.turns.as_slice())
            .unwrap_or(&[])
    }

    pub fn fake_triggers(&self) -> &'static [(&'static str, &'static str)] {
        if deepseek::USE_FAKE_RESPONSES {
            deepseek::FAKE_TRIGGERS
        } else {
            &[]
        }
    }

    /// The block waiting for Approve or Deny, if any. Lives on the chat that
    /// owns it so it is saved and restored with everything else.
    pub fn pending(&self) -> Option<&Reply> {
        self.active_session().and_then(|s| s.chat.pending.as_ref())
    }

    /// The header the model wrote above the current pending block, if any.
    pub fn pending_header(&self) -> Option<&str> {
        self.active_session()
            .and_then(|s| s.chat.pending_header.as_deref())
    }

    /// The footer the model wrote below the current pending block, if any.
    pub fn pending_footer(&self) -> Option<&str> {
        self.active_session()
            .and_then(|s| s.chat.pending_footer.as_deref())
    }

    /// The held zap report as its label and text, if one is waiting.
    pub fn held_zap_report(&self) -> Option<(&str, &str)> {
        self.active_session()
            .and_then(|s| s.held_zap_report.as_ref())
            .map(|(label, text)| (label.as_str(), text.as_str()))
    }


    // ---- counters ----

    pub(crate) fn reset_chain_counters(&mut self, chat_id: &str) {
        if let Some(session) = self.session_mut(chat_id) {
            session.reset_chain_counters();
        }
    }

    pub(crate) fn reset_thinking(&mut self, chat_id: &str) {
        if let Some(session) = self.session_mut(chat_id) {
            session.reset_thinking();
        }
    }
}

/// A subagent is always waiting on its parent, not the user: a deliberate
/// reply hands the work back, and anything else is the parent's to handle
/// (a stuck subagent is reported to its parent). Its tab takes no red
/// waiting-on-the-user mark.
fn subagent_waiting_on_parent(s: &Session) -> bool {
    s.chat.parent.is_some()
}
