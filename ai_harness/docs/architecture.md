# Architecture

The crate split below is a proposal *(default)*. Adjust if it doesn't fit, and note it in
`decisions.md`.

## Crates

| Crate | Holds |
|---|---|
| `app` | Entry point, eframe/egui setup, wiring. Starts the tokio worker thread. |
| `app_core` | Everything that isn't drawing: turns and chats, storage, reply parser, zap/shell runners, DeepSeek client, controller (state machine). |
| `every_page_ever` | UI: main pages, modals, reusable components. |

UI talks to the controller through events and state. UI code does no I/O.

## Implemented modules

Current modules in `app_core`: `chat`, `controller`, `core`, `deepseek`, `reply` (parses a model reply into one action per `reply_format.md`), `settings`, `shell` (runs one shell block as a fresh `bash -c` with `/tmp/ai_harness_scratch` as the working folder), `storage`, `zap_client` (Unix socket client to zapgui: sends one chain, collects the report).

## Threads

- UI thread: egui.
- Background thread: tokio runtime. reqwest streams the response, runners execute
  commands.
- Worker to UI: a channel. The worker calls `ctx.request_repaint()` after sending.

## Data

Turn types to store:

- User message (with attachments)
- Assistant reply (kind: text / zap / shell; flags: interrupted, auto-run)
- Zap result
- Shell output sent by the user
- App-generated correction message
- Denial message

A chat is an id, a name, and an append-only list of turns. One JSON file per chat.
Operations: save, load, list, rename, delete.

## History and API usage

- The UI shows only the latest turn, but the **full history is sent on every request**.
- History is **append-only**. Each request extends the previous prefix. Never rewrite or
  reorder earlier turns. This keeps DeepSeek's context caching effective and cost low.
- Interrupted replies stay in history, flagged. When building API messages, append a short
  note like `[interrupted by user]` to the partial text.

## Runners

- **Zap runner:** passes the block body to zap and captures stdout, stderr and result.
- **Shell runner:** every shell block is a fresh process. The app keeps no working-directory
  state. Output is shown to the user and not sent to the model automatically.

Both must be cancellable.
