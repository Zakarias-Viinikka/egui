# Status
AI-maintained. Newest log entry on top, kept short. When the log passes about 12 entries,
move the oldest to status_archive.md.
## Current state
Everything here is assumed compiled and working: the user reports problems, not successes.
cargo test --workspace last ran 12 tests, all passing. The controller, caps and UI have no
tests.
Works:
- Three-column UI, chats on disk, sidebar (new, select, rename, delete), settings window.
- Real DeepSeek streaming (deepseek-flash, reasoning_content flowing into the thinking
  display).
- Parser with header and footer around a block; pending block fills the central pane
  with the header above the command, the footer below, buttons pinned at the bottom.
- Approve/deny, zap through zapgui, shell flow (live output, Esc/Ctrl+S interrupts).
- Caps: 3 format errors, 10 auto-reads, 3 zap errors, 2 empty replies. Stop saves the
  partial reply (turn marked interrupted), focuses the chatbox. Full history sent each
  request. Auto-sent labels: zap report, zap error report, zap denied, zap cancelled,
  pre-approval list, shell output, reasoning forwarded, format correction.
- Pre-approved shell commands: propose block, list block, per-chat list, Commands window.
- rg routes as Frame::RgRun with the model's first absolute path as cwd. retry and last
  route as plain text Request frames so zapgui's text handler picks them up. Both auto-run.
- Copy reply button in the main pane and the history view. Ctrl+Shift inserts a linebreak
  in the chatbox; plain Enter sends. Ctrl+Space sends typed text (or "continue" when the
  chatbox is empty).
Known gaps:
- Pasting into the chatbox doesn't move the cursor to the end.
- A retry block after a zap error asks for approval when it should auto-run.
- After zapgui's review window returns (approve or deny), the harness drops the result
  instead of forwarding it. Needs zap-side work to hold the socket open through the
  review.
## Log
### 2026-11-29: Header, footer, pending fills the pane
- Done: text before and after a block is legal. Header sits above the opening marker,
  footer below the closing marker, both captured on ParsedReply. Pending block moved
  out of the bottom panel into the central pane and fills it: header scrolls above
  the command, footer below, Approve/Deny row pinned at the bottom. Ctrl+Shift inserts
  a linebreak. Copy reply button in the main pane and the history view. reply_format.md
  updated.
- Left: none.
### 2026-11-29: Real API, rg routing, retry routing
- Done: USE_FAKE_RESPONSES is false. deepseek-flash plus reasoning_content confirmed
  against the docs. rg blocks go out as Frame::RgRun with the model's first absolute
  path as cwd. retry and last go out as plain text Request frames so zapgui's text
  handler picks them up. zap_client gained ChainKind and handles 0x17 plus 0x20-0x29.
  architecture.md updated.
- Left: cat/ls/head/tail/wc/t are still rejected by zapgui's chain parser.
### 2026-11-29: Pre-approved blocks, empty-reply cap
- Done: propose and list blocks. Per-chat pre-approved list. Byte-exact shell
  auto-run. reasononly path auto-forwards the reasoning trace when a reply had
  reasoning but no text, capped at 2 in a row. testing.md updated.
- Left: none.
### 2026-11-28: Zap-error auto-run and controller split
- Done: after a zap error report goes back, the model's next zap block auto-runs
  without harness approval, so the user only clicks the first block. The 3-in-a-row
  zap error cap still applies. The controller was split across 13 files under
  controller/ following the naming conventions: core.rs, main_for_*.rs,
  actions_on_*.rs, poll/. architecture.md updated to point at the folder. The fake
  baderr and errfix triggers now auto-run to the cap / to the correction;
  testing.md updated.
- Left: none.
### 2026-11-28: Pre-approved cleanup
- Done: dropped the defaults list entirely (Settings editor, config file, add-from-defaults
  in the Commands window). The only way a command enters the list is a propose block the
  user approves. Approving a propose block for a command already on the list sends
  "already approved" back and drops the pending block. Fake triggers simplified to
  propose / run / list, one job each. turn_flow.md, decisions.md, testing.md updated.
- Left: the user must add the two new markers to their system prompt.
### 2026-11-28: Pre-approved commands built
- Done: propose-pre-approval and list-pre-approvals blocks parse and route through the
  pending UI and an immediate reply respectively. Chat holds the pre-approved list
  (serde-defaulted so old chats load). A shell block whose trimmed command matches
  byte-exactly an entry in the current chat auto-runs and auto-sends its output (no
  output panel). Settings gains a defaults editor; a Commands button in the main pane's
  top-left opens a window listing the chat's commands with remove buttons plus the
  defaults with add buttons. Defaults persist as JSON in the config folder.
  reply_format.md, architecture.md, decisions.md, turn_flow.md updated.
- Left: the user must add the propose marker (two euro signs) and list marker (two
  section signs) to their system prompt; the docs identify them by code point.
### 2026-11-28: Dashed border on auto-run turns
- Done: auto-run turns in the right column now show a dashed grey border instead of a
  solid one, painted by hand over the frame. ui.md updated.
- Left: none.
### 2026-11-28: Height caps for bottom panel, sidebar, Settings, Fake
- Done: bottom panel wraps everything above the chatbox in one scroll capped at 300 pt;
  the chatbox stays outside so it's always reachable. Sidebar chat list capped at 600 pt.
  Settings window wrapped in a scroll capped at 500 pt. Fake triggers list capped at
  400 pt. ui.md updated.
- Left: none.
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