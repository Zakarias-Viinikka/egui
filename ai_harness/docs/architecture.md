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
| `controller/` | State machine, split across one file per job. core.rs holds the Controller struct and constructor; every other file has a name that says what it does (main_for_*, actions_on_*). poll/ drains the three channels once per frame. |
| `reply` | Parser and `is_read` (see `reply_format.md`) |
| `deepseek` | SSE streaming client and the fake model (see `testing.md`) |
| `zap_client` | Socket client to zapgui (see `zap_integration.md`). Carries `ChainKind` and handles three request frame kinds: request (0x01, plain text), chain_run (0x05), rg_run (0x06), plus reply frame decoding for 0x17 and 0x20-0x29. |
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

A chat is an id, a name, `created_ms`, a list of pre-approved shell commands, and an
append-only list of turns. A turn is one user
message plus its reply:

```
Turn { user, reply, auto, auto_sent }
```

- `auto`: the reply was a zap read the app ran without approval.
- `auto_sent`: `Some(label)` when the app wrote the user message (`zap report`,
  `zap error report`, `format correction`).
- New fields use `#[serde(default)]` so older chat files still load.

The controller carries `pending_header` and `pending_footer` as `Option<String>` next to
`pending`; all three are cleared together.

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

- **Zap:** the block goes to zapgui over a Unix socket and the report comes back. retry
  and last route as plain text Request frames, which zapgui's text handler picks up. rg
  routes as RgRun with the model's first absolute path as cwd; everything else routes as
  ChainRun with the scratch folder as cwd. Read verbs (cat, ls, head, tail, wc, t) also
  attempt the text route, but zapgui rejects them — that's the known-broken path.
- **Shell:** every block is a fresh process with no working-directory state. Output is
  shown to the user. A block is sent to the model automatically only when its command
  matches a pre-approved entry in the current chat.
- Stop drops a running zap chain's result. Shell blocks can't be cancelled yet.