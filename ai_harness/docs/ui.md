# UI

## Layout

Full screen. On startup no chat is open: the main pane is empty and there is no chatbox
until New chat + or a saved chat is selected.

- **Left sidebar:** saved chats, with the current unsaved chat pinned above them (a chat is
  saved on its first message). Header: New chat +, ⚙ Settings, and a Fake button while the
  fake model is on (`testing.md`). Click selects. Double-click, right-click or `…` renames
  or deletes (inline Yes/No). New, select and delete-current are blocked while busy.
- **Main pane:** shows only the latest turn. Top right: `context: N turns`. The reply scroll
  area fills the space above the bottom panel.
- **Right column:** one row per turn, scrolled to the newest. Clicking a row shows that turn
  read-only with a Go back button and the same `context` label; the chatbox is hidden
  meanwhile.

### Main pane bottom panel

An `egui::Panel::bottom`, so the reply area never draws under it. Top to bottom: red status
line, storage error, shell output, shell-running spinner, pending block, zap-running
spinner, Stop button (while busy), chatbox.

## Auto turns

- Reply that was an auto-run read: right-column row reads `N · read`, dimmed, with a thin
  grey solid border; the history view heading is "Assistant (auto-run read, no approval)".
- User message written by the app: amber line "auto-sent by the app: <label>" above it in
  the main pane, `N · auto-sent` in the right column, "App, auto-sent (<label>)" in the
  history view.
- Not built: a dashed border, and a one-line summary such as `read src/main.rs`.

## Chatbox

- Enter sends. Capped at 150 pt, then scrolls.
- Focus: Ctrl+F, and automatically after Approve, Deny, Dismiss and Send to model.
- Not built: large pastes becoming attachment chips (threshold in `decisions.md`).

## Pending block

A framed box with an opaque fill tinted to its accent: `zap` blue, `shell` amber. A 1.5 px
accent stroke, a monospace wrapped body, and Deny / Approve buttons on the right. Bodies
over 12 lines scroll in an area capped at 180 pt; shorter ones draw as a plain label.

## Shell output

A `shell output` group with the exit code, stdout and stderr, in a scroll area capped at
180 pt. Buttons: Send to model and Dismiss.

## Thinking display (not built)

The reasoning stream goes into a buffer. The UI shows one snippet at a time, replaced about
every 1.5 s regardless of network speed. The final answer is never acted on while
streaming; parse and act after the stream finishes.

## Keyboard

| Key | Action |
|---|---|
| Enter | Send (in the chatbox) |
| Ctrl+Space | Approve the pending block; else send pending shell output; else send "continue" |
| Esc | Deny the pending block; else dismiss shell output |
| Ctrl+S | Stop |
| Ctrl+F | Focus the chatbox (leaves an old-turn view) |

## Scroll areas

Every scroll area has an explicit `id_salt` (egui's debug-build ID-clash warning otherwise)
and a height cap. Caps: pending body 180 pt, shell output 180 pt, chatbox 150 pt, status
line 80 pt. The turn list sticks to the bottom. New UI that can grow with content gets a
cap too. The sidebar, settings window and Fake window have none yet, and the bottom panel
has no max height.