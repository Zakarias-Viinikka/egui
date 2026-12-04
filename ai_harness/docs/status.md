# Status
AI-maintained. Newest log entry on top, kept short. When the log passes about 12 entries,
move the oldest to status_archive.md.
## Current state
Everything here is assumed compiled and working: the user reports problems, not successes.
The read verbs copied from zapcli have tests under
app_core/src/zap_read_copied_from_zapcli/tests/, one file per verb plus the block runner.
The last full cargo test --workspace run was before those landed and its count has not
been refreshed since. The controller, caps and UI have no tests.
Works:
- Three-column UI, chats on disk, sidebar (new, select, rename, delete), settings window.
- Tabs: one per open chat, a + for a new one, an x to close. Every tab keeps its own
  in-flight state, so a background tab keeps streaming. zapgui's socket runs one chain
  at a time, so a second tab's chain waits.
- Real DeepSeek streaming (deepseek-flash, reasoning_content flowing into the thinking
  display).
- Parser with header and footer around a block; pending block fills the central pane
  with the header above the command, the footer below, buttons pinned at the bottom.
- Approve/deny, zap through zapgui, shell flow (live output, Esc/Ctrl+S interrupts).
- Caps: 3 format errors, 20 auto-reads, 3 zap errors, 2 empty replies. Stop saves the
  partial reply (turn marked interrupted), focuses the chatbox. Full history sent each
  request. Auto-sent labels: zap report, zap error report, zap denied, zap cancelled,
  pre-approval list, shell output, reasoning forwarded, format correction.
- Pre-approved shell commands: propose block, list block, per-chat list, Commands window.
- rg routes as Frame::RgRun with the model's first absolute path as cwd. retry and last
  route as plain text Request frames and read stream-framed replies like a chain does.
  Both ask for approval first; they are sent straight through only when they follow a
  zap error report.
- cat, head, tail, wc, ls and t run inside the harness (zap_read_copied_from_zapcli),
  copied from zapcli. zap's wire has no read verbs, so zapgui never sees them.
- Copy reply button in the main pane and the history view. Shift+Enter, and Ctrl+Shift+Enter
  with it, inserts a linebreak in the chatbox; plain Enter sends. Ctrl+Space sends typed text
  (or "continue" when the chatbox is empty).
- Enter while the tab in front is busy holds the text as that chat's approval note and
  clears the chatbox; the note is appended to whatever the app sends to the model next,
  automatic or manual.
- Regenerate redoes the last reply in place.
Known gaps:
- Pasting into the chatbox doesn't move the cursor to the end (a big paste becomes a chip
  and does place the caret; a small one may not).
- A restored zap block is sent to zapgui as a fresh chain, so `retry` has nothing to
  retry from after a restart. Accepted.
- zap_integration.md documents `0x14` stream clear, and neither client path reads it.
  It doesn't occur for chains or retries today.
- Tabs are memory only: which chats were open is not saved, so startup reopens just the
  chat that was in front. Closing a tab that is working is refused.
## Log
### 2026-12-01: No tab at startup; Gemini thoughts
- Done: startup reopens exactly one tab, the chat that was in front last time (newest
  saved chat when that id is gone), and never the other tabs that were open. The empty
  pane still draws "No chat open." when there are no saved chats.
- Found and fixed: a streamed Gemini reply that counted to 1,000 carried no thought
  parts at all. Every chunk was logged and none had `thought: true`; the last one had
  only `thoughtSignature`, which is metadata rather than summary text, and usageMetadata
  never mentioned thought tokens. The cause was the model's default thinking level,
  MINIMAL, which spends nothing. Setting thinkingLevel HIGH made thought parts arrive
  and the existing thinking display light up, so the part parser was right all along.
- Note: the Gemini client logs its request body once per task and any chunk mentioning
  thought or usageMetadata. That is how the above was seen and what to read first if a
  request is rejected field by field.
### 2026-12-01: Gemini provider, first pass
- Done: Chat has a `provider` field (DeepSeek or Gemini), defaulting to DeepSeek so
  older chat files load unchanged.
- Done: `gemini.rs` mirrors `deepseek::stream_chat`'s signature and events. The request
  body puts the system prompt in `systemInstruction`, renames the assistant role to
  model, and asks for thoughts; parts marked `thought` go to the thinking display.
  Key travels in the `x-goog-api-key` header.
- Done: second key in settings, at `<config>/ai_harness/gemini_api_key` with
  `GEMINI_API_KEY` as fallback, plus a field for it in the settings window.
- Done: a chat with no turns shows a line above the chatbox naming the backend it will
  use, with a button that switches it. After the first message the line is gone and the
  provider is fixed. The top row's turn counter shows · Gemini.
- Done: confirmed against the real API. System instruction, multi-turn history, plain
  text streaming, the completion reason and the in-band error envelope all arrive as the
  client expects.
- Done: one Gemini request in flight across all tabs, through a single-permit semaphore
  held for the whole task including retries. The rest queue in arrival order. Retries
  use exponential backoff with jitter, honour Retry-After and RetryInfo.retryDelay, retry
  on 408, 429, 500, 502, 503, 504 and on connection failures before any text, never
  retry 400, 401 or 403, never restart once text has reached the UI, and stop at five
  tries. A 429 whose details name a per-day quota is reported as used up rather than
  retried. Stop aborts the task, which releases the permit and cancels a wait or a
  backoff. The egui thread never waits: the task holds the permit, not the frame.
- Left: quotas are not shown. Reading remaining quota from Google needs OAuth, a Cloud
  project and an IAM role rather than an API key, so a free key has no way to ask. The
  numbers are per project and not published, so they are not hardcoded either. A 429
  naming a per-day quota is reported as used up in the chat and nothing more.
### 2026-11-30: Tabs, one per open chat
- Done: the central pane's top is a row of tabs with the tab in front selected, an x per
  tab and a + for a new chat. Clicking one brings it forward; a tab that is working draws
  italic and its x is disabled. Closing leaves the chat saved.
- Done: the Controller stopped having one current chat. `Session` in controller/core.rs
  holds the chat plus everything about the work in flight on it (reply, streaming flag
  and handle, stream epoch, status, thinking, held zap report, zap and shell state, the
  four counters), and the Controller holds a list of them plus `active`. The UI reads the
  tab in front through methods that take the active id.
- Done: stream events carry the chat id and a per-session epoch, so a chunk lands in the
  right tab and a straggler from a cancelled request is dropped. The old `if !streaming
  { continue }` guard in poll is gone; a closed tab is dropped by the id lookup instead.
- Done: zapgui's socket runs one chain at a time, so a chain from a tab that doesn't hold
  it waits in `zap_queue` and starts when the first reports. Reads never wait.
- Done: the waiting popup now also fires when a block arrives in a background tab, not
  only when the window is unfocused.
- Done: the UI keeps the composer state (text, chips, open history view, deny reason,
  previews) per tab, keyed by chat id, so switching never carries text between chats.
- Done: new_chat and select_chat no longer refuse while busy, since that would defeat
  the tabs. Delete and close still refuse for a chat that is working.
- Done: architecture.md, ui.md and turn_flow.md updated.
- Left: tested only by `cargo check --workspace` (clean); not yet exercised in the
  running app.