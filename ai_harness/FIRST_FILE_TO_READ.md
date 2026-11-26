# Read this first

A native desktop chat app (Rust, egui, DeepSeek API). The model replies, the app shows
exactly one proposed action (zap or shell), the user approves or denies, and results flow
back to the model.

**Project root:** `/home/zakke/ProgStuff/egui/ai_harness`

You can't see the user's current folder. Zap rejects relative write paths, so always use
absolute paths (or `~/`) in chains.

## Always read

- `docs/zap.md`: every file read and edit goes through zap.

## Then read by scope

| Working on | Read |
|---|---|
| Anything unclear, or the big picture | `docs/spec.md` |
| Which crate/module something belongs in | `docs/architecture.md` |
| Reply parser, markers, format errors | `docs/reply_format.md` |
| Controller, approvals, auto-reads, retries, caps, deny, stop/continue | `docs/turn_flow.md`, `docs/architecture.md` |
| Zap / shell runners | `docs/architecture.md`, `docs/turn_flow.md` |
| API client, streaming, history sent to the API | `docs/architecture.md`, `docs/spec.md` |
| Storage (chats on disk) | `docs/architecture.md` |
| UI layout, chatbox, thinking display, right column | `docs/ui.md`, `docs/architecture.md` |
| Keyboard shortcuts | `docs/ui.md`, `docs/decisions.md` |
| Unsure whether a default is final | `docs/decisions.md` |

## Rules

- **Never edit `todo.md`.** It belongs to the user.
- Record what you did in `docs/status.md`.
- Don't invent behavior. If the docs don't cover it, ask.
- Values marked *(default)* in the docs can change. Check `docs/decisions.md` first.
- The DeepSeek system prompt is handled by the user. The app just loads it from a place
  the user controls. Don't write or edit prompts.
- Changes to zap itself are out of scope. Treat zap as a black box.
