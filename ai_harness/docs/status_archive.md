# Status archive

Older entries from `status.md`, condensed. Newest on top, same as status.md.

### 2026-11-30: Regenerate redoes the last reply
- A Regenerate button in the main pane asks for the last reply again. The turn stays and keeps its user message; its reply is cleared and streams in again. Request building moved into `start_stream`.
### 2026-11-30: Typing while busy rides along
- Enter while busy holds the text in the chat's approval note instead of dropping it. Appending lives in one place, `send_internal`. `hold_approval_note` adds to what is already held. A dismissed shell output and a Stop don't wipe it.
### 2026-11-30: The last four list items
- Ctrl+Shift+Space approves and auto-sends a shell's output. Copy button per fenced code block. Inline backticks draw as a tinted monospace span. rg writes each file's path once (done in zapgui).
### 2026-11-30: The waiting popup fires
- put_pending spawns the popup when the window is unfocused; a held zap denial pops too. Nothing pops on a restore.
### 2026-11-30: A popup binary the app can spawn
- fading_popup copied into app/src/bin, installed as ~/.local/bin/ai_harness_popup by local_cargo.sh's b branch.
### 2026-11-30: A retry block reaches zapgui
- The route decision now runs before the chain verdict, so retry and last leave as plain Request frames instead of being rejected as unreadable.
### 2026-11-30: Deny and cancel wait for a reason
- Denied, cancelled and timed-out zap results are held with a Reason field instead of being sent at once. Ctrl+W sends rephrase.
### 2026-11-30: Ctrl+W asks for the reply again, plainer
- Ctrl+W sends the word rephrase. Ignored while busy or while a block waits.
### 2026-11-30: The model's reply draws larger
- Prose draws a fifteenth larger, code scales with it, and long code lines wrap instead of scrolling sideways.
### 2026-11-30: The app reopens the chat you were in
- The open chat's id goes in last_chat; startup reopens it, falls back to the newest chat.
### 2026-11-30: A bigger chatbox
- Chatbox text a tenth larger, 8 rows, cap 450 pt; bottom panel cap 600 pt.
### 2026-11-30: Pastes lose their trailing blank lines
- A paste is cut at its last visible character; one line break is put back.
### 2026-11-30: Shift+Enter breaks the line, delete is instant
- Bare Enter sends only; Ctrl+Shift+Enter reads as Shift+Enter. Chat delete confirmation removed.
### 2026-11-29: A pending block survives a restart
- Pending block, header, footer and approval note live on the Chat with serde defaults. Unparseable chains go back to the model as a zap error instead of being shown for approval.
### 2026-11-29: The harness log rotates too
- log::rotate_at_startup moves the log past 512 KB to ai_harness.log.1.
### 2026-11-29: Retry reaches the screen, zapgui gets a log
- send_request now reads the same frame set as run_chain. zapgui gained a rotating log. Shell blocks with && draw one step per line; exit 0 is no longer appended.
### 2026-11-29: A log file, and why retry was silent
- app_core/src/log.rs. The silent retry was zap's side: handle_retry set no notify, so finish did nothing.
### 2026-11-29: Reads run in the harness
- cat, head, tail, wc, ls and t copied from zapcli into zap_read_copied_from_zapcli. The controller routes Request, Read and Chain from every line of a block.
### 2026-11-29: Header, footer, pending fills the pane
- Header before and footer after a block are legal. Pending block fills the central pane with Approve/Deny pinned at the bottom. Ctrl+Shift inserts a linebreak. Copy reply button.
### 2026-11-29: Real API, rg routing, retry routing
- USE_FAKE_RESPONSES false, deepseek-flash with reasoning_content. rg goes out as RgRun. retry and last go out as plain text Request frames. zap_client handles 0x17 and 0x20-0x29.
### 2026-11-29: Pre-approved blocks, empty-reply cap
- propose and list blocks, per-chat list, byte-exact shell auto-run, reasononly path auto-forwards the reasoning trace, capped at 2 in a row.
### 2026-11-28: Zap-error auto-run and controller split
- After a zap error report the model's next zap block auto-runs. Controller split across 13 files under controller/.
### 2026-11-28: Pre-approved cleanup
- Defaults list dropped; the only way in is an approved propose block. Fake triggers simplified to propose / run / list.
### 2026-11-28: Pre-approved commands built
- propose and list blocks. Chat holds the pre-approved list. Byte-exact shell auto-run. Commands window in the main pane.
### 2026-11-28: Dashed border on auto-run turns
- Auto-run turns in the right column show a dashed grey border, painted by hand over the frame.
### 2026-11-28: Height caps for bottom panel, sidebar, Settings, Fake
- Bottom panel scroll capped at 300 pt; sidebar chat list at 600 pt; Settings at 500 pt; Fake triggers at 400 pt.
### 2026-11-28: Docs pass for decisions and pre-approved design
- Locked open decisions (no shell timeout or output cap, corrected edit auto-runs after a zap error, no per-read summary) and designed the pre-approved shell command system.
### 2026-11-28: Attachment chips for big pastes
- A paste of 1000+ chars becomes a chip. Chip bodies prepended to the typed text in build_api_messages; Turn.chips stores them.
### 2026-11-28: Startup opens the oldest chat, Ctrl+N for new
- Controller::new selects the oldest saved chat. Ctrl+N is New chat.
### 2026-11-28: Thinking display and system prompt loader
- Reasoning buffered and shown as one snippet, click for a frozen snapshot. Fake triggers think / thinkloop. System prompt at <config>/ai_harness/system_prompt.md. Mid-stream DeepSeek errors detected instead of hanging.
### 2026-11-28: Pending title, deny reason, interrupted replies, shell interrupt
- Pending block heading (Zap / Shell, terminal icon on Shell). Deny opens an inline reason box; Esc cancels it. Stop saves the partial reply with interrupted = true. Shell output streams live and interrupts with Esc or Ctrl+S (SIGINT to the process group). Docs avoid backticks and the app's literal markers.
### 2026-11-27: Docs cleanup
- Trimmed duplicated and stale text. New docs: zap_integration.md, testing.md, status_archive.md. FIRST_FILE_TO_READ.md map updated.
### 2026-11-27: Chatbox focus after approve, deny, dismiss, send
- Those four actions set focus_chatbox, by button or shortcut.
### 2026-11-27: Scroll caps and bottom-stuck turn list
- Turn list sticks to the bottom. Caps and id_salts on the shell output, chatbox, status line and old-turn view.
### 2026-11-27: Bottom panel
- Pending block, shell output, chatbox and status lines moved into Panel::bottom so reply text no longer shows through a tall pending block.
### 2026-11-27: Ctrl+F focuses the chatbox
- Ctrl+F focuses the chatbox and leaves an old-turn view.
### 2026-11-27: Opaque fills on the pending block and shell output
- Tinted opaque fill on the pending block, neutral fill on shell output.
### 2026-11-27: Scroll area ID clash fix
- Explicit `id_salt` on every scroll area in `HomePage/view.rs` (egui debug warning with the long and slow triggers).
### 2026-11-27: Fake model, scripted replies and trigger menu
- `fake_reply` follows trigger words and what comes back (reports, corrections). `FAKE_TRIGGERS` is the single table. Sidebar Fake button opens a window; clicking a trigger fills the chatbox.
### 2026-11-27: Marks for auto-run reads and app-written messages
- `Turn.auto` and `Turn.auto_sent` (serde default), labels in the main pane, right column and history view. Labelled: zap report, zap error report, format correction. Not labelled: typed messages, Continue, deny, sent shell output.
### 2026-11-27: Auto-run zap reads and zap error cap
- `reply.rs` `is_read`; read cap 10 at the time of writing, later raised to 20; zap error cap 3 via `zap_client::is_error_report`; Stop also drops a running zap chain's result (`zap_epoch`); `is_busy` includes `zap_running`.
### 2026-11-26: Shell flow, full history send, format-error correction
- `shell::run_block` (fresh `bash -c`, cwd `/tmp/ai_harness_scratch`) and the `shell output` group with Send to model / Dismiss.
- Ctrl+Space sends pending shell output; Esc denies or dismisses.
- `build_api_messages` sends the whole chat; `context: N turns` label.
- Format-error auto-correction, cap 3.
- Pending block visuals (tinted title and stroke, 12-line scroll threshold).

### 2026-11-26: Zap integration and rebuilt turn flow
- `Turn { user, reply }`; `Controller::current` is `Option<Chat>`, starting `None`. Old chat files were invalidated by the shape change (the one old file was deleted).
- Right column of numbered turns with Go back; Ctrl+S stops; Ctrl+Space approves or sends "continue".
- `reply::parse` (Text / Zap / Shell / FormatError). `zap_client::run_chain` over the Unix socket, frame format inlined. Fake replies cycle text / zap / shell / broken.

### 2026-11-26: Sidebar fix
- The sidebar lists only saved chats, so New chat + always works. Delete visibly removes a row. Empty sidebar shows a hint.

### 2026-11-26: Chats on disk and the sidebar
- `chat` and `storage`: one JSON file per chat, temp file + rename. `Controller` holds the current chat and the saved list. Sidebar: new, select, rename, delete.
- A chat is auto-named from the first line of its first message (40 chars) while it is still "New chat".

### 2026-11-26: Dark theme and settings window
- Dark theme forced at startup. The gear Settings window saves the API key to `<config>/ai_harness/api_key` (0600). File first, `DEEPSEEK_API_KEY` second (a change from `spec.md`'s env var default).

### 2026-11-26: Step 2, send a message and show the streamed reply
- `deepseek` streams `/chat/completions` (SSE) as `StreamEvent`s. `Controller` owns the tokio runtime and `poll()` drains events. Model is the const `deepseek-flash`. Reasoning deltas are parsed but dropped.
- Dependencies added at guessed versions: `futures-util`, `reqwest` (rustls), `serde`, `serde_json`, `tokio`.

### 2026-11-26: Step 1, empty three-column window
- `HomePage::view::draw`: left sidebar, right turns column, central main pane. `eframe` added to `every_page_ever`.