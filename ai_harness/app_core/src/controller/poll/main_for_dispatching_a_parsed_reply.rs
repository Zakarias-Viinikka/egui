//! The big match: what to do with each parsed reply shape.

use super::super::controller_state::Controller;
use super::super::types::Status;
use crate::failure_log::FailureKind;
use crate::reply::{self, ParsedReply, Reply};

const FORMAT_ERROR_CAP: u32 = 3;
const READ_CHAIN_CAP: u32 = 35;
/// The continue check a parent waiting on a subagent is asked. The tag line
/// tells the model the message is the app's, not the user speaking.
const CONTINUE_CHECK: &str = "do you want to continue work? if yes continue otherwise just answer no\n\nAUTOMATIC RESPONSE SO YOU CAN CONTINUE WORK AFTER SUBAGENT TALKS TO YOU";
pub(crate) const EMPTY_REPLY_CAP: u32 = 2;

impl Controller {
    pub(crate) fn dispatch_parsed_reply(&mut self, chat_id: &str, parsed: ParsedReply) {
        let header = parsed.header;
        let footer = parsed.footer;
        let reply = parsed.reply;
        let chat_id = chat_id.to_string();
        let is_reasoning_only = if let Reply::Text(_) = &reply {
            self.session(&chat_id)
                .is_some_and(|s| s.reply.trim().is_empty() && !s.thinking_full.trim().is_empty())
        } else {
            false
        };
        if !is_reasoning_only {
            self.with_session(&chat_id, |session| session.empty_reply_count = 0);
        }
        match reply {
            Reply::Zap(block) if reply::is_read(&block) => {
                self.clear_pending(&chat_id);
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                });
                let at_cap = self
                    .session(&chat_id)
                    .is_some_and(|s| s.read_count >= READ_CHAIN_CAP);
                if !at_cap {
                    let marked = self
                        .with_session(&chat_id, |session| {
                            session.read_count += 1;
                            if let Some(turn) = session.chat.turns.last_mut() {
                                turn.auto = true;
                            }
                        })
                        .is_some();
                    if marked {
                        self.save_session(&chat_id);
                        self.start_zap(&chat_id, block);
                    }
                } else {
                    self.with_session(&chat_id, |session| {
                        session.status = Status::Failed(format!(
                            "{READ_CHAIN_CAP} reads in a row. Waiting for you; Continue lets it go on."
                        ));
                    });
                    self.bump_error(crate::error_stats::READ_CHAIN_CAP);
                    self.handle_subagent_stuck(
                        &chat_id,
                        &format!("{READ_CHAIN_CAP} reads in a row."),
                    );
                }
            }
            Reply::Zap(mut block) => {
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                    session.read_count = 0;
                });
                let after_error = self
                    .session(&chat_id)
                    .and_then(|s| s.chat.turns.last())
                    .and_then(|t| t.auto_sent.as_deref())
                    == Some("zap error report");
                // After a zap error the model has to try retry first. A zap
                // edit that neither starts with retry nor says it is skipping
                // retry deliberately is refused before the user sees it, the
                // same way an unparseable block is, and goes back as a zap
                // error report so the next attempt auto-runs.
                let is_retry =
                    super::super::main_for_running_a_zap_chain::first_word(&block) == "retry";
                // The failed chain may carry a retry id (`zap-retry:<id>`).
                // A retry the model wrote without one gets it put in, so
                // zapgui picks this chain's record when it holds several.
                if is_retry && !retry_names_id(&block) {
                    if let Some(id) =
                        self.session(&chat_id).and_then(|s| s.retry_id.clone())
                    {
                        block = insert_retry_id(&block, &id);
                    }
                }
                let says_skip = format!(
                    "{}\n{}",
                    header.as_deref().unwrap_or(""),
                    footer.as_deref().unwrap_or("")
                )
                .to_lowercase()
                .contains("skipping retry deliberately");
                let must_retry = self.session(&chat_id).is_some_and(|s| s.must_retry);
                // Only an edit chain is held to it: a run chain (cd with
                // cargo or run) can't be rebuilt by retry, and a request
                // like last is not a chain at all, so those go through
                // without the skip phrase.
                if must_retry && !is_retry && !says_skip && reply::is_edit_chain(&block) {
                    self.clear_pending(&chat_id);
                    let epoch = self
                        .session(&chat_id)
                        .map(|s| s.zap_epoch)
                        .unwrap_or_default();
                    self.handle_zap_socket_result(
                        &chat_id,
                        epoch,
                        Ok((
                            crate::zap_client::ChainKind::Failed,
                            "zap: nothing was written. this block did not run: the last zap edit chain failed, so the next zap edit block must either start with retry or carry the text skipping retry deliberately above or below the block. To retry, the first line starts with retry (followed by @<id> when the report gave a retry id, e.g. retry @r3f2a-7) plus the failed step numbers (or bare retry for every unapplied step), then one corrected step body per number, written like a normal chain step; retry reruns the whole chain from step 1 with those bodies. To abandon the failed chain and resend everything, write skipping retry deliberately above or below the block.".to_string(),
                        )),
                    );
                    return;
                }
                if must_retry {
                    self.with_session(&chat_id, |session| session.must_retry = false);
                }
                // Zapgui applies chains inside a whitelisted folder with no
                // review window of its own, so asking here as well meant
                // clicking twice for work it already trusts.
                if after_error {
                    self.clear_pending(&chat_id);
                    self.start_zap(&chat_id, block);
                    return;
                }
                // `retry` and `last` are plain text requests, not chains:
                // zapgui's text side handles them, and its chain parser has
                // no such word, so a chain verdict would come back
                // Unparseable before a request that zapgui could answer
                // ever got out of here. They open a review window on
                // zapgui's side, so this asks for approval here first, the
                // same as a chain that needs it.
                use super::super::main_for_running_a_zap_chain::{route_for, Route};
                if matches!(route_for(&block), Route::Request) {
                    self.put_pending(&chat_id, Reply::Zap(block), header, footer);
                    return;
                }
                use crate::zap_whitelist_copied_from_zapgui::ChainVerdict;
                match crate::zap_whitelist_copied_from_zapgui::chain_verdict(&block) {
                    ChainVerdict::AutoRun => {
                        self.clear_pending(&chat_id);
                        self.start_zap(&chat_id, block);
                    }
                    ChainVerdict::Ask => {
                        self.put_pending(&chat_id, Reply::Zap(block), header, footer);
                    }
                    ChainVerdict::Unparseable(e) => {
                        self.clear_pending(&chat_id);
                        // Sending the block anyway would reach zapgui's own
                        // parser, which is the one that actually decides.
                        // But the user shouldn't be asked to approve a block
                        // the harness could not read, so this goes back to
                        // the model the same way a socket error does: same
                        // label, same cap.
                        let raw = self
                            .session(&chat_id)
                            .map(|s| s.reply.clone())
                            .unwrap_or_default();
                        // Deliberate replies were already delivered to the
                        // parent for this reply; a regenerated copy would
                        // deliver them again, so no regen then.
                        let delivered = !reply::deliberate_replies(&raw).is_empty();
                        if self.on_model_failure(
                            &chat_id,
                            FailureKind::UnreadableBlock,
                            &raw,
                            &e,
                            !delivered,
                        ) {
                            // The bump normally happens in
                            // handle_zap_result_inner, which regen skips.
                            self.bump_error(crate::error_stats::UNREADABLE_BLOCK);
                            return;
                        }
                        let epoch = self
                            .session(&chat_id)
                            .map(|s| s.zap_epoch)
                            .unwrap_or_default();
                        self.handle_zap_socket_result(
                            &chat_id,
                            epoch,
                            Err(format!(
                                "{e} (the harness could not parse this block, so it was not sent to zapgui)"
                            )),
                        );
                    }
                }
            }
            Reply::Shell(block) => {
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                    session.read_count = 0;
                });
                let trimmed = block.trim();
                let matched = self
                    .session(&chat_id)
                    .is_some_and(|s| s.chat.pre_approved.iter().any(|cmd| cmd == trimmed));
                let shell_running = self.session(&chat_id).is_some_and(|s| s.shell_running);
                if matched && !shell_running {
                    self.clear_pending(&chat_id);
                    let repaint = self.repaint.clone();
                    match crate::shell::spawn_block(&block, repaint) {
                        Ok(run) => {
                            self.with_session(&chat_id, |session| {
                                session.shell_running = true;
                                session.shell_output = Some(String::new());
                                session.shell_auto_send = true;
                                session.shell_run = Some(run);
                            });
                        }
                        Err(e) => {
                            self.with_session(&chat_id, |session| {
                                session.shell_auto_send = false;
                            });
                            self.bump_error(crate::error_stats::SHELL_ERROR);
                            self.send_internal(
                                &chat_id,
                                format!("shell error: {e}"),
                                Some("shell output".to_string()),
                                Vec::new(),
                            );
                        }
                    }
                } else {
                    self.put_pending(&chat_id, Reply::Shell(block), header, footer);
                }
            }
            Reply::Text(_) => {
                self.clear_pending(&chat_id);
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                    session.read_count = 0;
                });
                // A plain-text reply from a parent that is still waiting on
                // a subagent is not taken as the final answer: the app asks
                // the model whether it wants to carry on. Yes leaves the
                // turn waiting on the subagent (no red mark, no popup). No
                // makes the text before the question the answer, drops the
                // question turn, and the chat waits on the user.
                if !is_reasoning_only
                    && !self.is_subagent_chat(&chat_id)
                    && self.is_awaiting_subagent(&chat_id)
                {
                    let asked = self
                        .session(&chat_id)
                        .and_then(|s| s.chat.turns.last())
                        .and_then(|t| t.auto_sent.as_deref())
                        == Some("continue check");
                    if !asked {
                        self.send_internal(
                            &chat_id,
                            CONTINUE_CHECK.to_string(),
                            Some("continue check".to_string()),
                            Vec::new(),
                        );
                        return;
                    }
                    let answer = self
                        .session(&chat_id)
                        .map(|s| s.reply.trim().to_lowercase())
                        .unwrap_or_default();
                    self.drop_continue_check(&chat_id);
                    if answer.starts_with("no") {
                        self.subagent_awaiting.retain(|(p, _)| p != &chat_id);
                        self.notify_if_not_visible(
                            &chat_id,
                            "the model is waiting for your reply",
                        );
                    }
                    return;
                }
                if !is_reasoning_only && !self.is_subagent_chat(&chat_id) {
                    // The model said its piece and nothing is running, so the
                    // chat now waits on the user. Same rule as a pending
                    // block, so a reply landing in a background tab or an
                    // unfocused window isn't missed. A subagent has no tab
                    // to call the user back to; its card shows its reply.
                    self.notify_if_not_visible(&chat_id, "the model is waiting for your reply");
                }
                if is_reasoning_only {
                    self.bump_error(crate::error_stats::EMPTY_REPLY);
                    let (raw, reasoning) = self
                        .session(&chat_id)
                        .map(|s| (s.reply.clone(), s.thinking_full.clone()))
                        .unwrap_or_default();
                    // Logged only: an empty reply always takes the
                    // reasoning-forward path, never a regeneration.
                    self.on_model_failure(
                        &chat_id,
                        FailureKind::EmptyReply,
                        &raw,
                        &reasoning,
                        false,
                    );
                    let count = self
                        .with_session(&chat_id, |session| {
                            session.empty_reply_count += 1;
                            session.empty_reply_count
                        })
                        .unwrap_or(0);
                    if count < EMPTY_REPLY_CAP {
                        let reasoning = self
                            .with_session(&chat_id, |session| {
                                let reasoning = session.thinking_full.clone();
                                session.reset_thinking();
                                reasoning
                            })
                            .unwrap_or_default();
                        let msg = format!(
                            "Your last message had no text, only reasoning. This message is automatically forwarded so that reasoning isn't lost — you can't see your own reasoning in the conversation, only the text you sent. Do not respond to it directly. Your reasoning: [{reasoning}]"
                        );
                        self.send_internal(
                            &chat_id,
                            msg,
                            Some("reasoning forwarded".to_string()),
                            Vec::new(),
                        );
                    } else {
                        self.with_session(&chat_id, |session| {
                            session.status = Status::Failed(format!(
                                "{EMPTY_REPLY_CAP} empty replies in a row. Waiting for you."
                            ));
                        });
                        self.handle_subagent_stuck(
                            &chat_id,
                            &format!("{EMPTY_REPLY_CAP} empty replies in a row."),
                        );
                    }
                }
            }
            Reply::FormatError(e) => {
                self.clear_pending(&chat_id);
                self.bump_error(crate::error_stats::FORMAT_ERROR);
                let raw = self
                    .session(&chat_id)
                    .map(|s| s.reply.clone())
                    .unwrap_or_default();
                if self.on_model_failure(&chat_id, FailureKind::FormatError, &raw, &e, true) {
                    return;
                }
                let count = self
                    .with_session(&chat_id, |session| {
                        session.format_error_count += 1;
                        session.format_error_count
                    })
                    .unwrap_or(0);
                if count < FORMAT_ERROR_CAP {
                    let correction = format!(
                        "Format error: {e}. One block per message, or a header followed by exactly one block. No text after the block. Do not resend. Reply with text only — explain what you were trying to do — and wait for me to respond."
                    );
                    self.send_internal(
                        &chat_id,
                        correction,
                        Some("format correction".to_string()),
                        Vec::new(),
                    );
                } else {
                    self.with_session(&chat_id, |session| {
                        session.status = Status::Failed(format!(
                            "{FORMAT_ERROR_CAP} format errors in a row. Waiting for you."
                        ));
                    });
                    self.handle_subagent_stuck(
                        &chat_id,
                        &format!(
                            "{FORMAT_ERROR_CAP} format errors in a row. Last one: {e}"
                        ),
                    );
                }
            }
            Reply::SubagentStart(id, text) => {
                self.clear_pending(&chat_id);
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                    session.read_count = 0;
                });
                self.start_subagent(&chat_id, &id, text);
            }
            Reply::SubagentTalk(id, text) => {
                self.clear_pending(&chat_id);
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                    session.read_count = 0;
                });
                self.talk_to_subagent(&chat_id, &id, text);
            }
            Reply::WebSearch(prompt) => {
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                    session.read_count = 0;
                });
                self.put_pending(&chat_id, Reply::WebSearch(prompt), header, footer);
            }
            Reply::ProposePreApprove(command) => {
                self.put_pending(&chat_id, Reply::ProposePreApprove(command), header, footer);
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                    session.read_count = 0;
                });
            }
            Reply::ListPreApprovals => {
                self.clear_pending(&chat_id);
                self.with_session(&chat_id, |session| {
                    session.format_error_count = 0;
                    session.read_count = 0;
                });
                let list = self
                    .session(&chat_id)
                    .map(|s| s.chat.pre_approved.clone())
                    .unwrap_or_default();
                let text = if list.is_empty() {
                    "none".to_string()
                } else {
                    list.join("\n")
                };
                self.send_internal(
                    &chat_id,
                    text,
                    Some("pre-approval list".to_string()),
                    Vec::new(),
                );
            }
        }
    }
}

impl Controller {
    /// Drops the continue-check question turn (the ask and its yes/no
    /// answer) and puts the displayed message and reply back on the turn
    /// before it, which is the text the question was asked about.
    fn drop_continue_check(&mut self, chat_id: &str) {
        self.with_session(chat_id, |session| {
            if session
                .chat
                .turns
                .last()
                .and_then(|t| t.auto_sent.as_deref())
                == Some("continue check")
            {
                session.chat.turns.pop();
                session.show_latest_turn();
            }
        });
        self.save_session(chat_id);
    }
}

/// Whether a retry block already names a record: `retry @<id>` has an
/// `@` token after the word on the first line.
fn retry_names_id(block: &str) -> bool {
    let first = block
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut words = first.split_whitespace();
    words.next();
    words.next().is_some_and(|w| w.starts_with('@'))
}

/// Puts ` @<id>` right after the word retry on the first non-empty line,
/// leaving the rest of the block (numbers, drops, body) as written.
fn insert_retry_id(block: &str, id: &str) -> String {
    let mut done = false;
    let mut out: Vec<String> = Vec::new();
    for line in block.lines() {
        if !done {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("retry") {
                let lead = &line[..line.len() - trimmed.len()];
                out.push(format!("{lead}retry @{id}{rest}"));
                done = true;
                continue;
            }
        }
        out.push(line.to_string());
    }
    out.join("\n")
}
