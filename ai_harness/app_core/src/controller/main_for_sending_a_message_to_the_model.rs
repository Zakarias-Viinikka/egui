//! Building the API message list and starting a request.

use super::core::{Controller, Status};
use crate::chat::{Chat, Provider, DEFAULT_NAME, Turn};
use crate::deepseek::{self, ApiMessage};
use crate::gemini;

impl Controller {
    pub fn send(&mut self, text: String) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.reset_chain_counters(&chat_id);
        self.send_internal(&chat_id, text, None, Vec::new());
    }

    pub fn send_with_chips(&mut self, text: String, chips: Vec<String>) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.reset_chain_counters(&chat_id);
        self.send_internal(&chat_id, text, None, chips);
    }

    /// Adds a user message to one chat and starts a request for it. Every
    /// send goes through here, automatic or manual, so the held note is
    /// appended in one place and no path can forget it or add it twice.
    pub(crate) fn send_internal(
        &mut self,
        chat_id: &str,
        text: String,
        auto_label: Option<String>,
        chips: Vec<String>,
    ) {
        let streaming = self.session(chat_id).is_none_or(|s| s.streaming);
        if streaming {
            crate::log::note("send_internal", "dropped: a reply is still streaming");
            return;
        }
        self.with_session(chat_id, |session| {
            session.held_zap_report = None;
            session.shell_output = None;
            session.zap_result = None;
        });
        self.clear_pending(chat_id);
        self.reset_thinking(chat_id);
        let provider = self
            .session(chat_id)
            .map(|session| session.chat.provider)
            .unwrap_or_default();
        let key = self.key_for(provider);
        if !deepseek::USE_FAKE_RESPONSES && key.is_none() {
            let message = match provider {
                Provider::DeepSeek => {
                    "No API key set. Open settings (the cogwheel) and enter it.".to_string()
                }
                Provider::Gemini => {
                    "No Gemini API key set. Open settings (the cogwheel) and enter it."
                        .to_string()
                }
            };
            self.with_session(chat_id, |session| {
                session.status = Status::Failed(message);
            });
            return;
        }
        let api_key = key.unwrap_or_default();
        // The one place a held note and its chips ride along with a send.
        // Taking them empties them, so no path can add either twice. They sit
        // after the checks above, so a send that never happens keeps them
        // instead of eating them.
        let (mut text, note_chips) = self.append_approval_note(chat_id, text);
        // Gemini drops a user turn with no text, which leaves the request
        // ending on a model turn (400). Chips count as content.
        if text.trim().is_empty() && chips.is_empty() && note_chips.is_empty() {
            text = "(empty message)".to_string();
        }
        // Chips the caller passed come first, then the ones held with the
        // note. Both go ahead of the text when the request is built.
        let mut chips = chips;
        chips.extend(note_chips);
        let pushed = self.with_session(chat_id, |session| {
            if session.chat.turns.is_empty() && session.chat.name == DEFAULT_NAME {
                session.chat.name = title_from(&text);
            }
            session.chat.turns.push(Turn {
                user: text.clone(),
                reply: String::new(),
                auto: false,
                auto_sent: auto_label,
                interrupted: false,
                chips,
            });
            session.last_user_message = text.clone();
        });
        if pushed.is_none() {
            return;
        }
        self.save_session(chat_id);
        self.start_stream(chat_id, provider, api_key);
    }

    /// Asks for the last reply again. The turn stays where it is and keeps
    /// the user message it answered; only its reply is cleared and streamed
    /// in again, so a reply that went wrong can be redone without adding a
    /// turn to the history. A held note is left alone: nothing is being sent
    /// that it could ride along with.
    pub fn regenerate_last_reply(&mut self) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        if self.chat_busy(&chat_id) {
            return;
        }
        let has_turns = self.session(&chat_id).is_some_and(|s| !s.chat.turns.is_empty());
        if !has_turns {
            return;
        }
        let provider = self
            .session(&chat_id)
            .map(|session| session.chat.provider)
            .unwrap_or_default();
        let key = self.key_for(provider);
        if !deepseek::USE_FAKE_RESPONSES && key.is_none() {
            let message = match provider {
                Provider::DeepSeek => {
                    "No API key set. Open settings (the cogwheel) and enter it.".to_string()
                }
                Provider::Gemini => {
                    "No Gemini API key set. Open settings (the cogwheel) and enter it."
                        .to_string()
                }
            };
            self.with_session(&chat_id, |session| {
                session.status = Status::Failed(message);
            });
            return;
        }
        let api_key = key.unwrap_or_default();
        self.clear_pending(&chat_id);
        self.reset_chain_counters(&chat_id);
        let user = self
            .with_session(&chat_id, |session| {
                session.held_zap_report = None;
                session.shell_output = None;
                session.zap_result = None;
                let turn = session.chat.turns.last_mut()?;
                turn.reply.clear();
                turn.interrupted = false;
                turn.auto = false;
                turn.auto_sent = None;
                Some(turn.user.clone())
            })
            .flatten();
        let Some(user) = user else {
            return;
        };
        self.with_session(&chat_id, |session| {
            session.last_user_message = user;
        });
        self.save_session(&chat_id);
        self.start_stream(&chat_id, provider, api_key);
    }

    /// The key a provider needs, when one is set.
    fn key_for(&self, provider: Provider) -> Option<String> {
        match provider {
            Provider::DeepSeek => self.api_key.clone(),
            Provider::Gemini => self.gemini_api_key.clone(),
        }
    }

    /// Marks one tab as streaming and starts a request with the history as
    /// it stands. The turn being answered is already in place.
    fn start_stream(&mut self, chat_id: &str, provider: Provider, api_key: String) {
        let system_prompt = self.system_prompt.clone();
        let Some(epoch) = self
            .with_session(chat_id, |session| {
                session.reply.clear();
                session.status = Status::Streaming;
                session.streaming = true;
                // A straggler from a cancelled task carries the old epoch.
                session.stream_epoch += 1;
                session.stream_epoch
            })
        else {
            return;
        };
        // A long Gemini chat hands over before the request is built, so the
        // prompt that goes out is the note and the turn being answered
        // rather than everything. Saved, so the same point holds next time.
        let handed_over = self
            .with_session(chat_id, |session| crate::handover::maybe_apply(&mut session.chat))
            .unwrap_or(false);
        if handed_over {
            self.save_session(chat_id);
        }
        let messages = match self.session(chat_id) {
            Some(session) => build_api_messages(&session.chat, &system_prompt),
            None => return,
        };
        crate::log::note(
            "start_stream",
            &format!(
                "chat={chat_id} provider={provider:?} messages={} system_prompt_len={}",
                messages.len(),
                system_prompt.len()
            ),
        );
        // One spawn shape for both backends: they take the same arguments
        // and send the same events, so nothing downstream needs to know
        // which one answered. The fake model is DeepSeek-shaped, so it stays
        // on DeepSeek even for a Gemini chat while it is switched on.
        let handle = if deepseek::USE_FAKE_RESPONSES || provider == Provider::DeepSeek {
            self.runtime.spawn(deepseek::stream_chat(
                api_key,
                chat_id.to_string(),
                epoch,
                messages,
                self.tx.clone(),
                self.repaint.clone(),
            ))
        } else {
            self.runtime.spawn(gemini::stream_chat(
                api_key,
                chat_id.to_string(),
                epoch,
                messages,
                self.tx.clone(),
                self.repaint.clone(),
                self.gemini_gate.clone(),
            ))
        };
        self.with_session(chat_id, |session| session.stream_handle = Some(handle));
    }
}

fn build_api_messages(chat: &Chat, system_prompt: &str) -> Vec<ApiMessage> {
    // Where the context starts. Past a handover this is not 0, and the first
    // user message of the window carries the note, since the model is being
    // given no history and has to be told what it is looking at.
    let start = chat.handover_at.min(chat.turns.len());
    let mut out = Vec::with_capacity(chat.turns.len() * 2 + 2);
    if !system_prompt.trim().is_empty() {
        out.push(ApiMessage::system(system_prompt.to_string()));
    }
    // Past a handover the model gets turn 0 on its own, then the window from
    // start with the note ahead of it. Turn 0 is the message that named the
    // project root and the files in it, and the model has no other record of
    // them. start is at least 1 whenever this runs, so turn 0 can't repeat.
    if start > 0 {
        if let Some(first) = chat.turns.first() {
            out.push(ApiMessage::user(expand_chips(&first.user, &first.chips)));
            if !first.reply.is_empty() {
                out.push(ApiMessage::assistant(first.reply.clone()));
            }
        }
    }
    for (i, turn) in chat.turns[start..].iter().enumerate() {
        let mut user = expand_chips(&turn.user, &turn.chips);
        if i == 0 && start > 0 {
            user = format!("{}\n\n{user}", crate::handover::NOTE);
        }
        out.push(ApiMessage::user(user));
        if !turn.reply.is_empty() {
            out.push(ApiMessage::assistant(turn.reply.clone()));
        }
    }
    out
}

fn expand_chips(user: &str, chips: &[String]) -> String {
    if chips.is_empty() {
        return user.to_string();
    }
    let mut out = String::new();
    for (i, chip) in chips.iter().enumerate() {
        if i > 0 {
            out.push_str("\n\n");
        }
        out.push_str(chip);
    }
    if !user.trim().is_empty() {
        out.push_str("\n\n");
        out.push_str(user);
    }
    out
}

fn title_from(text: &str) -> String {
    const MAX: usize = 40;
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut title: String = line.chars().take(MAX).collect();
    if line.chars().count() > MAX {
        title.push('…');
    }
    if title.is_empty() {
        DEFAULT_NAME.to_string()
    } else {
        title
    }
}