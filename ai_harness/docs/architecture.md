# Architecture

UI talks to the controller through state and method calls. UI code does no I/O.

## Crates *(proposal; adjust and note it in `decisions.md`)*

| Crate | Holds |
|---|---|
| `app` | Entry point, eframe/egui setup, wiring. Also builds the fading_popup bin from app/src/bin/fading_popup.rs; local_cargo.sh installs it to ~/.local/bin/ai_harness_popup. Nothing else is a dependency on it. |
| `app_core` | Everything that isn't drawing. |
| `every_page_ever` | UI: main pages, modals, reusable components. |

## `app_core` modules

| Module | Holds |
|---|---|
| `chat` | `Chat`, `Turn`, `ChatSummary` |
| `storage` | One JSON file per chat, written via temp file + rename. Save, load, list, rename, delete. |
| `controller/` | State machine, split across one file per job: controller_state.rs holds the Controller struct and its constructor, session.rs one open tab, session_lookup.rs every getter the UI reads, pending_block.rs and held_note.rs the two blocks the UI puts up. Every other file has a name that says what it does (main_for_*, actions_on_*). poll/ drains the channels once per frame, then looks at every tab's shell run. The full list is in controller_files.md. |
| `reply` | Parser and `is_read` (see `reply_format.md`) |
| `deepseek` | SSE streaming client and the fake model (see `testing.md`) |
| `tavily` | The websearch block's client: one search call returning Tavily's generated answer. Not a chat backend. Also holds the retry schedule. |
| `zap_client` | Socket client to zapgui (see `zap_integration.md`). Carries `ChainKind` and handles three request frame kinds: request (0x01, plain text), chain_run (0x05), rg_run (0x06), plus reply frame decoding for 0x17 and 0x20-0x29. |
| `shell` | Shell block runner (see `zap_integration.md`) |
| `settings` | API key, system prompt, font size and last-open chat: load and save |
| `error_stats` | Counters of the model's slips, one per kind (format, zap, unreadable block, retry gate, empty reply, failed output, read cap, shell, search, missing subagent), saved in the config folder as error_stats.json and shown in the stats window in settings. |
| `failure_log` | Append-only model-output failure log and the auto-regenerate gate (see failures.md). |
| `popup` | Spawns the fading_popup bin, which tells the user the harness is waiting. When it fires is in turn_flow.md. |

Every file in app_core and every_page_ever is mapped in controller_files.md and
ui_files.md.

## Threads

- UI thread: egui.
- Background: tokio runtime. reqwest streams the response; zap and shell runners use
  `spawn_blocking`.
- Worker to UI: channels. Every stream event carries the chat id and the request's epoch,
  so a chunk lands in the right tab and one from a cancelled request is dropped. A web
  search has its own channel and epoch for the same reason. The worker calls the repaint
  callback after sending. The UI calls `Controller::poll()` once per frame.

## Data

A chat is an id, a name, `created_ms`, a list of pre-approved shell commands, an
append-only list of turns, and whatever the turn in progress needs to survive a restart:

```
Chat { id, name, created_ms, turns, pre_approved,
       pending, pending_header, pending_footer, approval_note, approval_chips,
       parent, subagent_id }

Turn { user, reply, auto, auto_sent, interrupted, chips }
```


- `auto`: the reply was a zap read the app ran without approval.
- `auto_sent`: `Some(label)` when the app wrote the user message (`zap report`,
  `zap error report`, `format correction`).
- `pending`: the block waiting for Approve or Deny, header and footer around it, and
  `approval_note` with `approval_chips` — the text and big pastes held at the moment of
  the approval, which ride along with the result instead of becoming a message of their
  own. The chips are prepended to the note when the request is built, the same way a
  turn's chips are. These live on the chat so they are saved with it and come back on
  load; nothing else restores them.
- New fields use `#[serde(default)]` so older chat files still load.

The controller reads all four from the chat and never keeps its own copy. Writes go
through `put_pending` / `clear_pending` (which save) and `hold_approval_note` /
`clear_approval_note` (which also save), so what is on disk can't drift from the screen.

## Tabs
A tab is a chat, so a chat has at most one tab. The Controller keeps `sessions`, one
Session per open tab, and `active`, the id of the tab in front. Subagents are Sessions
too, in `subagents` while they are only a parent's background children; picking one
from its indented sidebar row moves it into `sessions` as an ordinary tab, and closing
that tab puts it back in `subagents`. A Session is the chat plus
everything about the work in flight on it: the reply buffer, streaming flag and stream
handle, the stream epoch, status, the thinking trace, the held zap report, the zap flags
and epoch, the shell flags and run, the websearch flags and handle, and the four counters.
Nothing about in-flight work lives on the Controller itself, so a background tab keeps
streaming into its own buffer.

The UI reads the tab in front through Controller methods (`reply()`, `status()`,
`thinking_full()` and so on); the per-tab getters take the active id rather than a
parameter. Its composer state (typed text, chips, open history view) is per-tab in the UI
layer, keyed by chat id.

zapgui's socket runs one chain at a time. A chain is only started when no other tab holds
the socket; a second one waits in a queue on the Controller and starts when the first
reports. Reads run inside the harness and never wait. Only the tab in front can be stopped
(Ctrl+S), so a background tab's shell and chain are left alone.

Zap reports, denials, "continue", shell output and corrections are all plain user messages.
Storage location is in `decisions.md`.

## History and API usage

- The UI shows only the latest turn, but the history is sent on every request: one user
  message plus one assistant message per turn (none when the reply is empty).
- History is **append-only**. Each request extends the previous prefix. Never rewrite or
  reorder earlier turns. This keeps DeepSeek's context caching effective.

- Not built: interrupted replies. A stopped reply isn't saved (its turn keeps an empty
  reply). The plan was to keep it flagged and append `[interrupted by user]` when building
  API messages.

## Runners

- **Zap:** the block goes to zapgui over a Unix socket and the report comes back. last
  routes as a plain text Request frame, which zapgui's text handler picks up. rg routes as
  RgRun with the model's first absolute path as cwd; everything else routes as ChainRun
  with the scratch folder as cwd. Read verbs (cat, ls, head, tail, wc, t) run inside the
  harness and never reach zapgui.
- **Shell:** every block is a fresh process with no working-directory state. Output is
  shown to the user. A block is sent to the model automatically only when its command
  matches a pre-approved entry in the current chat.
- **Websearch:** the prompt goes to `tavily::search`, which returns the answer or a
  failure. The answer is auto-sent; a failure is shown in red and nothing is sent. It has
  its own channel rather than the stream one, because its result becomes a user turn
  rather than filling a reply buffer. One search runs at a time across every tab, through
  the same single-permit gate the spacing uses.
- Stop drops a running zap chain's result. Shell blocks can't be cancelled yet.