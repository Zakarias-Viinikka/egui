# Status archive

Older entries from `status.md`, condensed.

### 2026-11-27: Opaque fills on the pending block and shell output
- Tinted opaque fill on the pending block, neutral fill on shell output.
### 2026-11-27: Scroll area ID clash fix
- Explicit `id_salt` on every scroll area in `HomePage/view.rs` (egui debug warning with the long and slow triggers).
### 2026-11-27: Fake model, scripted replies and trigger menu
- `fake_reply` follows trigger words and what comes back (reports, corrections). `FAKE_TRIGGERS` is the single table. Sidebar Fake button opens a window; clicking a trigger fills the chatbox.
### 2026-11-27: Marks for auto-run reads and app-written messages
- `Turn.auto` and `Turn.auto_sent` (serde default), labels in the main pane, right column and history view. Labelled: zap report, zap error report, format correction. Not labelled: typed messages, Continue, deny, sent shell output.
### 2026-11-27: Auto-run zap reads and zap error cap
- `reply.rs` `is_read`; read cap 10; zap error cap 3 via `zap_client::is_error_report`; Stop also drops a running zap chain's result (`zap_epoch`); `is_busy` includes `zap_running`.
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
- Dark theme forced at startup. The ⚙ Settings window saves the API key to `<config>/ai_harness/api_key` (0600). File first, `DEEPSEEK_API_KEY` second (a change from `spec.md`'s env var default).

### 2026-11-26: Step 2, send a message and show the streamed reply
- `deepseek` streams `/chat/completions` (SSE) as `StreamEvent`s. `Controller` owns the tokio runtime and `poll()` drains events. Model is the const `deepseek-flash`. Reasoning deltas are parsed but dropped.
- Dependencies added at guessed versions: `futures-util`, `reqwest` (rustls), `serde`, `serde_json`, `tokio`.

### 2026-11-26: Step 1, empty three-column window
- `HomePage::view::draw`: left sidebar, right turns column, central main pane. `eframe` added to `every_page_ever`.
