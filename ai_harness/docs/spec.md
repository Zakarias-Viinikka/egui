# Spec overview

Detailed rules live in the other docs. This file is the big picture.

## Purpose

The user used to chat with DeepSeek in the web UI and manually copy-paste code blocks into
a custom shell tool. They now have an API key and want a native GUI that automates that
loop: the model replies, the app shows exactly one proposed action, the user approves or
denies, and results flow back to the model.

The app is intentionally small and opinionated. No multi-model support, no regenerate, no
branching.

## Stack

- Rust, egui (eframe) for the GUI.
- A tokio runtime on a background thread. reqwest streams the DeepSeek response. Events go
  to the UI over a channel, and the worker calls `ctx.request_repaint()`.
- Model: hardcoded to the DeepSeek flash model. Changing models means changing code.
  Check the current DeepSeek API docs for the exact model id and the name of the streamed
  reasoning field.
- API key from `<config>/ai_harness/api_key` (mode 0600), with `DEEPSEEK_API_KEY` as a fallback.
- Storage: one JSON file per chat, containing an append-only list of turns *(default)*.
- zap: the user's existing CLI tool.
  The app sends the block body to zapgui over its Unix socket and gets the report text
  back. The app does not need to know zap's syntax or paths. Making zap errors
  model-friendly is separate work on zap, not part of this app.

## System prompt

The user writes and stores prompts. The app only loads the prompt from a location the user
controls and sends it as the system message. Don't write prompts in this project.

## Out of scope

- Multiple models or providers. Gemini is not one: it is only reached through the
  websearch block (see turn_flow.md).
- Regenerate, branching, rewinding to old turns.
- A working-directory setting (app-level or per-chat).
- Showing the whole chat history in the main pane.

## Future

Forward requests to zap if zap gains MCP support. The one-action-at-a-time dispatch layer
already resembles tool dispatch, so this should slot in later. Don't build it now.

## Where the rest is

- Crates and data: `architecture.md`
- Reply format and parser: `reply_format.md`
- Turn flow, caps, stop/continue: `turn_flow.md`
- UI: `ui.md`
- Defaults and open questions: `decisions.md`
