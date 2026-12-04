//! The note that replaces the history when a Gemini chat gets long.
//!
//! A turn's input tokens are the whole history, so a long chat re-sends a
//! growing prompt every time until the free tier's per-minute token budget
//! rejects it. At the turn count below, one request stops carrying the
//! history and carries this note and the turn being answered instead. The
//! saved chat is untouched: the right column and the history view still
//! show every turn, and the model simply stops being given them.
//!
//! The note is written here rather than loaded from the settings folder,
//! which is where every other prompt lives, because it is the app's own
//! bookkeeping and not something the user edits.

use crate::chat::{Chat, Provider};

/// Turns since the last handover before one fires.
pub const HANDOVER_TURNS: usize = 50;

/// What the model is given in place of the history it no longer sees. It
/// names the situation, the constraints that still hold, and what is being
/// asked of it next.
pub const NOTE: &str = "\
You are picking up an existing chat with a single user through a desktop app. The \
conversation before this point is not being sent to you: it was handed over because \
it grew too large for the API's per-minute token budget. Treat this note as the \
context you would otherwise have read.

Setup: the app calls the Gemini API on the free tier with an API key. The tier is \
limited per minute and per day, so a request carrying a large prompt can be rejected \
with 429 RESOURCE_EXHAUSTED on input tokens per minute even when nothing is wrong \
with the request itself.

Constraints that still hold: the app stops rather than retrying when a 429 names a \
per-day quota, and it counts its own requests against the free tier's daily cap, \
shown beside the provider label. Requests carry the history from the last handover \
onward, so keep replies focused and do not ask for the earlier conversation to be \
re-sent.

The first message of the chat is included above this note. It is the original \
setup, and it is where the project's root path and its file layout were given, so \
read it before looking for anything on disk. Everything between it and the user's \
next message is missing.

Continue the work from the user's next message. If answering depends on something \
you were not told, say so plainly rather than guessing at what was said.";

/// Sets the point a Gemini chat's context starts from, when it is due. Returns
/// true when the chat changed and needs saving. DeepSeek chats never hand
/// over: their context caching depends on the history being append-only.
pub fn maybe_apply(chat: &mut Chat) -> bool {
    if chat.provider != Provider::Gemini {
        return false;
    }
    if chat.turns.len().saturating_sub(chat.handover_at) <= HANDOVER_TURNS {
        return false;
    }
    // The turn being answered is the only one the model still needs: it
    // carries the user's message and the note says what came before. Turn 0
    // is sent alongside regardless, so the setup that named the project root
    // survives the handover.
    chat.handover_at = chat.turns.len() - 1;
    crate::log::note(
        "handover::maybe_apply",
        &format!("chat={} turns={} handover_at={}", chat.id, chat.turns.len(), chat.handover_at),
    );
    true
}
