# Status
AI-maintained. Newest log entry on top, kept short. When the log passes about 12 entries,
move the oldest to status_archive.md.
## Current state
Everything here is assumed compiled and working: the user reports problems, not successes.
cargo test --workspace last ran 12 tests, all passing. The controller, caps and UI have no
tests.
Works:
- Three-column UI, chats on disk, sidebar (new, select, rename, delete), settings window.
- Streamed replies (fake model on; the real SSE path exists but hasn't been tried with a key).
- Parser, pending block (Zap/Shell heading, terminal icon on Shell, deny reason box),
  approve/deny, zap through zapgui, shell flow (live output, Esc/Ctrl+S interrupts).
- Caps: 3 format errors, 10 auto-reads, 3 zap errors. Stop saves the partial reply
  (turn marked interrupted), focuses the chatbox. Full history sent each request.
- Auto-run and auto-sent labels. Fake model with a trigger menu (testing.md).
Known gaps:
- Todo items left: real API key wiring.
- Height caps still to add: bottom panel, sidebar, settings window, Fake window.
- Zap error detection still guesses from report text. A structured error-type prefix from
  zapgui is a future zap-side improvement, out of scope for this project.
- Auto-run border is solid, not dashed.
- Pre-approved commands, the propose-pre-approval block, the list-pre-approvals block,
  and the defaults list in Settings are designed (see decisions.md, turn_flow.md,
  reply_format.md) but not built.
## Log
### 2026-11-28: Docs pass for decisions and pre-approved design
- Done: locked several open decisions (no shell timeout or output cap, corrected edit
  auto-runs after a zap error, typing-while-busy stays as-is, no per-read summary).
  Designed the pre-approved shell command system: per-chat list, persists with the chat,
  no cap on auto-approved runs, propose-pre-approval and list-pre-approvals blocks,
  manage UI in the main pane, defaults list in Settings. reply_format.md now identifies
  the marker characters by Unicode code point instead of typing them, and lists the
  planned new block types. Height cap principle captured for remaining scrollables.
- Left: log is over 12 entries; archiving the oldest to status_archive.md is due.
### 2026-11-28: Attachment chips for big pastes
- Done: a paste of 1000+ chars becomes a chip instead of going into the chatbox.
  Chips sit at the top of the composer in a wrapping row with an x to remove and a click
  to preview. Sent messages show the same chip top-right of the user message in the main
  pane and in the history view. Chip bodies are prepended to the typed text in
  build_api_messages; Turn.user stays the typed text, Turn.chips stores the bodies.
- Left: none.
### 2026-11-28: Startup opens the oldest chat, Ctrl+N for new
- Done: Controller::new selects the oldest saved chat if there is one, so the app
  starts on a chat instead of an empty main pane. Ctrl+N is a New-chat shortcut, same
  effect as the New chat + button.
- Left: none.
### 2026-11-28: Thinking display and system prompt loader
- Done: the reasoning stream is buffered and shown above the reply as one snippet,
  swapped about every 1.5 s, flushed when the answer starts. The whole trace accumulates
  in a separate buffer so clicking the "Thinking" line (or "Stopped Thinking" once done)
  opens a frozen snapshot popup. Fake triggers "think" (one turn) and "thinkloop" (about
  a minute of reasoning, every turn) exercise it. The fake reply flags thinking with a
  duration in ms, not by matching the answer text. System prompt file lives at
  <config>/ai_harness/system_prompt.md, edited from the Settings text area, sent as the
  first message on every request.
- Done: mid-stream errors (DeepSeek returns 200 with an error object and empty choices)
  are now detected; the parser returns Err instead of hanging until the socket closes.
- Left: real-API verification of the thinking display (works against the fake "think"
  trigger; needs a real key to confirm against DeepSeek).
### 2026-11-28: Pending title, deny reason, interrupted replies, shell interrupt
- Done: pending block has a centered heading (Zap / Shell) with a terminal icon on Shell.
  Deny opens an inline reason box (Ctrl+Space or Enter sends denied, not run. reason: ...;
  Esc cancels it). Stop saves the partial reply with interrupted = true, the turn list
  shows a x after the number, and the chatbox focuses. Shell blocks stream output live
  and can be interrupted with Esc or Ctrl+S (SIGINT to the process group). The fake
  model picks a random trigger from the help list when no trigger was typed. Docs no longer
  use backticks and avoid the app's literal marker characters (rule in
  FIRST_FILE_TO_READ.md).
- Left: none in this pass.
### 2026-11-27: Docs cleanup
- Done: trimmed duplicated and stale text. New docs: zap_integration.md, testing.md,
  status_archive.md. Updated the map in FIRST_FILE_TO_READ.md, which no longer points at
  a missing docs/zap.md and now says the AI may tick todo.md items.
- Left: spec.md not reviewed.
### 2026-11-27: Chatbox focus after approve, deny, dismiss, send
- Done: those four actions set focus_chatbox, by button or shortcut.
### 2026-11-27: Scroll caps and bottom-stuck turn list
- Done: the turn list sticks to the bottom. Caps and id_salts on the shell output,
  chatbox, status line and old-turn view.
### 2026-11-27: Bottom panel
- Done: pending block, shell output, chatbox and status lines moved into Panel::bottom,
  so reply text no longer shows through a tall pending block.
### 2026-11-27: Ctrl+F focuses the chatbox
- Done: Ctrl+F focuses the chatbox and leaves an old-turn view.
### 2026-11-27: Opaque fills on the pending block and shell output
- Done: tinted opaque fill on the pending block, neutral fill on shell output.
### 2026-11-27: Scroll area ID clash fix
- Done: explicit id_salt on every scroll area in HomePage/view.rs (egui debug warning
  with the long and slow triggers).
### 2026-11-27: Fake model, scripted replies and trigger menu
- Done: fake_reply follows trigger words and what comes back (reports, corrections).
  FAKE_TRIGGERS is the single table. Sidebar Fake button opens a window; clicking a
  trigger fills the chatbox.
### 2026-11-27: Marks for auto-run reads and app-written messages
- Done: Turn.auto and Turn.auto_sent (serde default), labels in the main pane, right
  column and history view. Labelled: zap report, zap error report, format correction.
  Not labelled: typed messages, Continue, deny, sent shell output.
### 2026-11-27: Auto-run zap reads and zap error cap
- Done: reply.rs is_read; read cap 10; zap error cap 3 via zap_client::is_error_report;
  Stop also drops a running zap chain's result (zap_epoch); is_busy includes zap_running.