# Status

AI-maintained progress notes. Newest entry on top. Keep entries short.

## Format

```
### <date>: <what was worked on>
- Done: ...
- Left / broken: ...
- Questions for the user: ...
```

## Log

### 2026-11-26: Shell flow, full history send, format-error correction
- Done: `app_core::shell::run_block` runs a shell block as a fresh `bash -c` with `current_dir` set to `/tmp/ai_harness_scratch`. The result is a `shell output` group in the main pane with Send to model and Dismiss buttons. Shell output is not sent to the model automatically, per spec.
- Ctrl+Space sends pending shell output when a shell output group is showing (after pending block, before the "continue" fallback). Esc denies the pending block, or dismisses shell output, when either is showing.
- Full history send: `Controller::build_api_messages` builds one user message per turn plus one assistant message per turn that has a reply, oldest to newest. Every request carries the whole chat. The main pane and the history view both show a small `context: N turns` label.
- Format-error auto-correction: when a reply parses as `Reply::FormatError`, the controller auto-sends a correction to the model capped at `FORMAT_ERROR_CAP` (3) in a row. A Text, Zap or Shell reply resets the count. A dropped cap sets status to Failed and stops.
- Pending block visuals: title word ("zap" / "shell") in a verb-tinted colour, 1.5 px stroke in that colour, monospace wrapped body. Bodies longer than 12 lines get a 180 pt scroll area; shorter ones draw as a plain label.
- Left / broken: reasoning / thinking display still deferred. Read auto-run cap and zap error retry cap not built.
- Questions for the user: none.
### 2026-11-26: Zap integration and rebuilt turn flow
- Done: `Turn` is one user message plus its reply (`{ user, reply }`), not a flat User/Assistant list. `Controller::current` is `Option<Chat>` and starts `None`; there is no chat until "New chat +" creates one, and deleting the current chat drops back to no chat. The main pane is empty when no chat is open, no chatbox. The sidebar pins the current unsaved chat row above the saved chats. The right column is a numbered row per turn of the current chat; clicking a row shows that turn read-only in place of the main pane with a Go back button. Ctrl+S stops a streaming reply. Ctrl+Space approves the pending action when one is present, otherwise sends "continue".
- `reply::parse` splits a model reply into Text / Zap / Shell / FormatError. `zap_client::run_chain` sends a chain to zapgui over the Unix socket as a ChainRun frame and collects the report (inlined frame format; working directory in the payload is `/tmp/ai_harness_scratch`). Zap blocks run through it on Approve; the report auto-sends as the next message. Shell blocks still stub. Fake replies cycle through text / zap / shell / broken so the flow runs end to end without an API key.
- Choices the docs don't cover: the `Turn` shape change invalidates old chat files on disk (the one old file was deleted). The zap socket client inlines the frame format rather than depending on `zap_wire`.
- Left / broken: shell blocks still stubbed; format-error auto-correction, thinking display, and full-history send are still deferred. Ctrl+S hasn't been exercised by the user.
- Questions for the user: none.
### 2026-11-26: Sidebar fix, no placeholder row for an unsent chat
- Done: The sidebar now lists only saved chats. An unsent new chat has no row, so New chat + always works (unless a reply is streaming), shows "New chat. Type a message below to start." in the main pane and focuses the chatbox. Delete on a saved chat visibly removes it. Empty sidebar shows a hint. This fixes the case where the only row was the unsaved placeholder, so Delete recreated it and New chat + was a no-op.
- Left / broken: not compiled yet. A message sent with no API key isn't saved, so no chat file appears until a key is set.
- Questions for the user: none

### 2026-11-26: Chats on disk and the sidebar (new, select, rename, delete)
- Done: `app_core::chat` (Chat, Turn, ChatSummary) and `app_core::storage`: one JSON file per chat in `<XDG_DATA_HOME or ~/.local/share>/ai_harness/chats/<id>.json`, written via temp file + rename. `Controller` holds the current chat and the saved list, with `new_chat`, `select_chat`, `rename_chat`, `delete_chat`. A new chat lives in memory and is saved on its first message. The sidebar has a "New chat +" button; each row has select (click), rename (double-click, right-click or the `…` menu) and delete (with inline Yes/No). New/select/delete-current are blocked while a reply is streaming, until Stop exists. The app starts on a fresh chat.
- Choices the docs don't cover: a chat is auto-named from the first line of its first message (40 chars) while its name is still "New chat". Only User and Assistant turns are stored so far. If a request fails, the user turn stays saved with no assistant turn after it.
- Left / broken: not compiled yet. The history is still not sent to the API (step 4), so an opened old chat shows its latest turn but the model doesn't see it. The `Turn` enum will grow in later steps (zap results, corrections, flags).
- Questions for the user: none

### 2026-11-26: Dark theme and settings window with API key
- Done: Dark theme forced at startup. ⚙ button in the sidebar header opens a Settings window (`Modals/settings.rs`) where the API key is entered (masked). The key is saved to `<config>/ai_harness/api_key` (`$XDG_CONFIG_HOME`, else `~/.config`), mode 0600, never inside the project (`app_core/src/settings.rs`). The `Controller` loads it at startup and uses a newly saved key immediately. `DEEPSEEK_API_KEY` is still a fallback when no key file exists.
- Left / broken: not compiled yet. `egui::Window::show(ctx, ...)` and `set_theme(ThemePreference::Dark)` are written from memory of the egui API. `spec.md` lists the env var as the *(default)* key source; this changes it to file first, env second. `decisions.md` was not read, so nothing was recorded there.
- Questions for the user: should this go into `decisions.md`?

### 2026-11-26: Step 2, send a message and show the streamed reply
- Done: `app_core::deepseek` streams `/chat/completions` (SSE) as `StreamEvent`s. `app_core::controller::Controller` owns the tokio runtime, spawns the request, and `poll()` drains events into `reply` and `status`. Home page has a chatbox (Enter sends) and a main pane showing the sent message and the streamed reply. Model is the const `deepseek-flash`; the key comes from `DEEPSEEK_API_KEY`. Reasoning deltas are parsed but dropped until step 3. Only the latest message is sent for now (step 4 adds history). The controller is built inside eframe's `|cc|` closure so the repaint callback has the egui context.
- Left / broken: not compiled yet. Added `futures-util`, `reqwest` (rustls, no default features), `serde`, `serde_json` and `tokio` as workspace deps. Version numbers are my guess at what's current.
- Questions for the user: none

### 2026-11-26: Step 1, empty three-column window
- Done: `HomePage::view::draw` shows a left sidebar panel, a right turns column and a central main pane, all with placeholder headings. `drawing_requirements.rs` now just calls it. Added `eframe` to `every_page_ever`.
- Left / broken: not compiled yet. The `egui::Panel::left/right(...).show(ui, ...)` calls follow the existing `CentralPanel::show(ui, ...)` pattern; the exact 0.36 panel API is unchecked.
- Questions for the user: none
