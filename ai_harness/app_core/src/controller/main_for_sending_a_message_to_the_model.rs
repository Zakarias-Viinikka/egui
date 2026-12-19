//! Building the API message list and starting a request.

use super::controller_state::Controller;
use super::types::Status;
use crate::chat::{Chat, DEFAULT_NAME, Turn};
use crate::deepseek::{self, ApiMessage};

impl Controller {
    pub fn send(&mut self, text: String) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.reset_chain_counters(&chat_id);
        self.note_user_said(&chat_id, &text);
        self.send_internal(&chat_id, text, None, Vec::new());
    }

    pub fn send_with_chips(&mut self, text: String, chips: Vec<String>) {
        let Some(chat_id) = self.active.clone() else {
            return;
        };
        self.reset_chain_counters(&chat_id);
        self.note_user_said(&chat_id, &text);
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
        // A search this chat still had out would land its answer on top of
        // the reply this send starts, so it is dropped here. The epoch makes
        // sure a result already on the wire is thrown away too.
        self.stop_web_search_of(chat_id);
        let key = self.api_key.clone();
        if !deepseek::USE_FAKE_RESPONSES && key.is_none() {
            let message =
                "No API key set. Open settings (the cogwheel) and enter it.".to_string();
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
        // A user turn with no text leaves the request ending on a model
        // turn, which the API rejects (400). Chips count as content.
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
        self.start_stream(chat_id, api_key);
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
        let key = self.api_key.clone();
        if !deepseek::USE_FAKE_RESPONSES && key.is_none() {
            let message =
                "No API key set. Open settings (the cogwheel) and enter it.".to_string();
            self.with_session(&chat_id, |session| {
                session.status = Status::Failed(message);
            });
            return;
        }
        let api_key = key.unwrap_or_default();
        self.stop_web_search_of(&chat_id);
        self.clear_pending(&chat_id);
        self.reset_chain_counters(&chat_id);
        let user = self
            .with_session(&chat_id, |session| {
                session.held_zap_report = None;
                session.shell_output = None;
                session.zap_result = None;
                // A manual regenerate re-arms the once-per-turn auto-regen
                // budget.
                session.auto_regen_turn = None;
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
        self.start_stream(&chat_id, api_key);
    }

    /// The failure handlers' regenerate. Unlike the user's button it takes the
    /// chat id (the failing chat may be a background tab or a subagent), keeps
    /// the turn's auto/auto_sent (the zap gate reads auto_sent), leaves the cap
    /// counters alone (they are the backstop), and drops the failed reply's
    /// reasoning. False means nothing was started and the caller should do its
    /// usual correction.
    pub(crate) fn auto_regenerate_last_reply(&mut self, chat_id: &str) -> bool {
        if self.session(chat_id).is_none_or(|s| s.streaming) {
            return false;
        }
        let key = self.api_key.clone();
        if !deepseek::USE_FAKE_RESPONSES && key.is_none() {
            return false;
        }
        let api_key = key.unwrap_or_default();
        self.stop_web_search_of(chat_id);
        self.clear_pending(chat_id);
        let cleared = self
            .with_session(chat_id, |session| {
                let turn = session.chat.turns.last_mut()?;
                turn.reply.clear();
                turn.interrupted = false;
                Some(())
            })
            .flatten()
            .is_some();
        if !cleared {
            return false;
        }
        self.reset_thinking(chat_id);
        self.save_session(chat_id);
        self.start_stream(chat_id, api_key);
        true
    }

    /// A reply that carried the model's tool-call token instead of an answer
    /// is thrown away, and the reasoning behind it is sent back so the thought
    /// isn't lost with the garbage. Nothing of the failed reply reaches the
    /// chat or the parser.
    ///
    /// Counted like an empty reply, so a model that keeps emitting the token
    /// stops after the same cap instead of looping forever.
    pub(crate) fn handle_failed_output(&mut self, chat_id: &str) {
        self.bump_error(crate::error_stats::FAILED_OUTPUT);
        let raw = self
            .session(chat_id)
            .map(|s| s.reply.clone())
            .unwrap_or_default();
        if self.on_model_failure(
            chat_id,
            crate::failure_log::FailureKind::FailedOutput,
            &raw,
            "reply contained the model's tool-call token",
            true,
        ) {
            return;
        }
        let count = self
            .with_session(chat_id, |session| {
                session.empty_reply_count += 1;
                session.reply.clear();
                session.mark_thinking_done();
                if let Some(turn) = session.chat.turns.last_mut() {
                    turn.reply.clear();
                }
                session.empty_reply_count
            })
            .unwrap_or(0);
        self.save_session(chat_id);
        if count >= super::poll::EMPTY_REPLY_CAP {
            self.with_session(chat_id, |session| {
                session.status = Status::Failed(format!(
                    "{} failed outputs in a row. Waiting for you.",
                    super::poll::EMPTY_REPLY_CAP
                ));
            });
            self.handle_subagent_stuck(
                chat_id,
                &format!("{} failed outputs in a row.", super::poll::EMPTY_REPLY_CAP),
            );
            return;
        }
        // Taken before the send: every send clears the reasoning trace, so the
        // text has to be copied out first or it goes out empty.
        let reasoning = self
            .with_session(chat_id, |session| {
                let reasoning = session.thinking_full.clone();
                session.reset_thinking();
                reasoning
            })
            .unwrap_or_default();
        let message = format!(
            "failed output was generated, so it was thrown away. here's what thought process of yours was preserved: [{reasoning}]. Do not respond to this message directly; answer my previous message again."
        );
        self.send_internal(
            chat_id,
            message,
            Some("failed output forwarded".to_string()),
            Vec::new(),
        );
    }

    /// Marks one tab as streaming and starts a request with the history as
    /// it stands. The turn being answered is already in place.
    fn start_stream(&mut self, chat_id: &str, api_key: String) {
        let system_prompt = self.system_prompt.clone();
        let Some(epoch) = self
            .with_session(chat_id, |session| {
                session.reply.clear();
                session.status = Status::Streaming;
                session.streaming = true;
                session.request_started_at = Some(std::time::Instant::now());
                session.last_reply_elapsed = None;
                // A straggler from a cancelled task carries the old epoch.
                session.stream_epoch += 1;
                session.stream_epoch
            })
        else {
            return;
        };
        // The memory file is shared by the whole chat tree, so it is keyed
        // by the top chat and made sure to exist before the model reads it.
        let memory_root = self.root_chat_id(chat_id);
        let memory_path = match crate::storage::ensure_memory_file(&memory_root) {
            Ok(path) => Some(path),
            Err(e) => {
                crate::log::note(
                    "start_stream",
                    &format!("could not prepare the memory file: {e}"),
                );
                None
            }
        };
        let messages = match self.session(chat_id) {
            Some(session) => {
                build_api_messages(&session.chat, &system_prompt, memory_path.as_deref())
            }
            None => return,
        };
        crate::log::note(
            "start_stream",
            &format!(
                "chat={chat_id} messages={} system_prompt_len={}",
                messages.len(),
                system_prompt.len()
            ),
        );
        let handle = self.runtime.spawn(deepseek::stream_chat(
            api_key,
            chat_id.to_string(),
            epoch,
            messages,
            self.tx.clone(),
            self.repaint.clone(),
        ));
        self.with_session(chat_id, |session| session.stream_handle = Some(handle));
    }
}

/// The local date and time, as "YYYY-MM-DD HH:MM". None when the clock
/// can't be read, so the system prompt still goes out without it.
fn now_local() -> Option<String> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::localtime_r(&secs, &mut tm) };
    if ok.is_null() {
        return None;
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min
    ))
}

/// Appended to the system prompt for a subagent chat only. The parent
/// model reaches a subagent with talk blocks and hears back only through
/// deliberate replies, so a subagent that writes ordinary text thinks it
/// answered while the orchestrator waits. This says which channel is
/// which, the same way the prompt file explains it to the parent.
const SUBAGENT_PROMPT: &str = "## You are a subagent\n\nThis chat was started by another chat, the orchestrator, with a subagent start block, and everything you receive comes from it as user messages. Your reasoning is never sent to it, but your answer text is: a reply that is plain text reaches the orchestrator as a message, and a reply that is a command block sends nothing until you write text. Write the answer as ordinary text, or put only part of it inside a deliberate reply block: the literal tag <deliberate reply> alone on its own line, the text, then the tag again on its own line; when there is one, only that part is sent. Keep it brief, then stop and wait for its next message. Be professional and patient with the orchestrator, not excessively warm.";

/// Told to every chat, subagents included, since a subagent shares the
/// memory file of the chat at the top of its tree. {path} is replaced with
/// the file's path.
const MEMORY_PROMPT: &str = "## Memory\n\nYour notes live in a markdown file at {path}. Read it with a zap read block whenever you want to recall something; it starts empty. Update it with a zap edit block (overwrite, append or replace) when you figure something out worth keeping for later. Writing to it is auto-approved, so the user is never asked about it. Subagents you start share the same file.";

fn build_api_messages(
    chat: &Chat,
    system_prompt: &str,
    memory_path: Option<&std::path::Path>,
) -> Vec<ApiMessage> {
    let mut out = Vec::with_capacity(chat.turns.len() * 2 + 2);
    let mut system = match now_local() {
        Some(now) => format!("today is: {now}\n\n{system_prompt}"),
        None => system_prompt.to_string(),
    };
    if let Some(path) = memory_path {
        system.push_str("\n\n");
        system.push_str(&MEMORY_PROMPT.replace("{path}", &path.display().to_string()));
    }
    if chat.parent.is_some() {
        system.push_str("\n\n");
        system.push_str(SUBAGENT_PROMPT);
    }
    if !system.trim().is_empty() {
        out.push(ApiMessage::system(system));
    }
    for turn in chat.turns.iter() {
        out.push(ApiMessage::user(expand_chips(&turn.user, &turn.chips)));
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