# Status

AI-maintained. Newest log entry on top, kept short. When the log passes about 12 entries,
move the oldest to `status_archive.md`.

## Current state

Everything here is assumed compiled and working: the user reports problems, not successes.
`cargo test --workspace` last ran 12 tests, all passing. The controller, caps and UI have no
tests.

Works:
- Three-column UI, chats on disk, sidebar (new, select, rename, delete), settings window.
- Streamed replies (fake model on; the real SSE path exists but hasn't been tried with a key).
- Parser, pending block, approve/deny, zap through zapgui, shell flow.
- Caps: 3 format errors, 10 auto-reads, 3 zap errors. Stop. Full history sent each request.
- Auto-run and auto-sent labels. Fake model with a trigger menu (`testing.md`).

Known gaps:
- Todo items left: thinking display, attachment chips, system prompt loading, real API key
  wiring.
- Interrupted replies aren't stored. Stop doesn't focus the chatbox. Shell blocks can't be
  cancelled.
- Deny sends immediately; a corrected edit after a zap error still needs approval. Both are
  open questions in `decisions.md`.
- Zap error detection only knows "nothing was written".
- Auto-run border is solid, not dashed, and there's no one-line read summary.
- No height cap on the bottom panel, sidebar or the settings and Fake windows.

## Log

### 2026-11-27: Docs cleanup
- Done: trimmed duplicated and stale text. New docs: `zap_integration.md`, `testing.md`, `status_archive.md`. Updated the map in `FIRST_FILE_TO_READ.md`, which no longer points at a missing `docs/zap.md` and now says the AI may tick `todo.md` items.
- Left: `spec.md` not reviewed.

### 2026-11-27: Chatbox focus after approve, deny, dismiss, send
- Done: those four actions set `focus_chatbox`, by button or shortcut.

### 2026-11-27: Scroll caps and bottom-stuck turn list
- Done: the turn list sticks to the bottom. Caps and `id_salt`s on the shell output, chatbox, status line and old-turn view.

### 2026-11-27: Bottom panel
- Done: pending block, shell output, chatbox and status lines moved into `Panel::bottom`, so reply text no longer shows through a tall pending block.

### 2026-11-27: Ctrl+F focuses the chatbox
- Done: Ctrl+F focuses the chatbox and leaves an old-turn view.

### 2026-11-27: Opaque fills on the pending block and shell output
- Done: tinted opaque fill on the pending block, neutral fill on shell output.

### 2026-11-27: Scroll area ID clash fix
- Done: explicit `id_salt` on every scroll area in `HomePage/view.rs` (egui debug warning with `long` and `slow`).

### 2026-11-27: Fake model, scripted replies and trigger menu
- Done: `fake_reply` follows trigger words and what comes back (reports, corrections). `FAKE_TRIGGERS` is the single table. Sidebar Fake button opens a window; clicking a trigger fills the chatbox.

### 2026-11-27: Marks for auto-run reads and app-written messages
- Done: `Turn.auto` and `Turn.auto_sent` (`serde(default)`), labels in the main pane, right column and history view. Labelled: zap report, zap error report, format correction. Not labelled: typed messages, Continue, deny, sent shell output.

### 2026-11-27: Auto-run zap reads and zap error cap
- Done: `reply::is_read`; read cap 10; zap error cap 3 via `zap_client::is_error_report`; Stop also drops a running zap chain's result (`zap_epoch`); `is_busy` includes `zap_running`.