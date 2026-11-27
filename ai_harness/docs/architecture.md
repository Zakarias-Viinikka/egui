# Architecture

UI talks to the controller through state and method calls. UI code does no I/O.

## Crates *(proposal; adjust and note it in `decisions.md`)*

| Crate | Holds |
|---|---|
| `app` | Entry point, eframe/egui setup, wiring. |
| `app_core` | Everything that isn't drawing. |
| `every_page_ever` | UI: main pages, modals, reusable components. |

## `app_core` modules

| Module | Holds |
|---|---|
| `chat` | `Chat`, `Turn`, `ChatSummary` |
| `storage` | One JSON file per chat, written via temp file + rename. Save, load, list, rename, delete. |
| `controller` | State machine. Owns the tokio runtime, counters, pending block, current chat. |
| `reply` | Parser and `is_read` (see `reply_format.md`) |
| `deepseek` | SSE streaming client and the fake model (see `testing.md`) |
| `zap_client` | Socket client to zapgui (see `zap_integration.md`) |
| `shell` | Shell block runner (see `zap_integration.md`) |
| `settings` | API key load and save |

`core.rs` exists but isn't described here.

## Threads

- UI thread: egui.
- Background: tokio runtime. reqwest streams the response; zap and shell runners use
  `spawn_blocking`.
- Worker to UI: channels. The worker calls the repaint callback after sending. The UI calls
  `Controller::poll()` once per frame.

## Data

A chat is an id, a name, `created_ms` and an append-only list of turns. A turn is one user
message plus its reply:

```
Turn { user, reply, auto, auto_sent }
```

- `auto`: the reply was a zap read the app ran without approval.
- `auto_sent`: `Some(label)` when the app wrote the user message (`zap report`,
  `zap error report`, `format correction`).
- New fields use `#[serde(default)]` so older chat files still load.

Zap reports, denials, "continue", shell output and corrections are all plain user messages.
Storage location is in `decisions.md`.

## History and API usage

- The UI shows only the latest turn, but the **full history is sent on every request**:
  one user message plus one assistant message per turn (none when the reply is empty).
- History is **append-only**. Each request extends the previous prefix. Never rewrite or
  reorder earlier turns. This keeps DeepSeek's context caching effective.
- Not built: interrupted replies. A stopped reply isn't saved (its turn keeps an empty
  reply). The plan was to keep it flagged and append `[interrupted by user]` when building
  API messages.

## Runners

- **Zap:** the block goes to zapgui over a Unix socket and the report comes back.
- **Shell:** every block is a fresh process with no working-directory state. Output is
  shown to the user and not sent to the model automatically.
- Stop drops a running zap chain's result. Shell blocks can't be cancelled yet.