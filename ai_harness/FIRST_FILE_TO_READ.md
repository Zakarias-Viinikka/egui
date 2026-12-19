# Read this first
A native desktop chat app (Rust, egui, DeepSeek API). The model replies, the app shows
exactly one proposed action (zap or shell), the user approves or denies, and results flow
back to the model.
**Project root:** /home/zakke/ProgStuff/egui/ai_harness
You can't see the user's current folder. Zap rejects relative write paths, so always use
absolute paths (or ~/) in chains. File reads and edits go through zap; its rules come
with the user's prompt, not from a file in this project.
## Start here
1. docs/status.md: what works, known gaps, the last sessions.
2. docs/todo.md: the task list.
3. The row below that matches the work.
## Docs map (all under docs/)
| Working on | Read |
|---|---|
| Big picture, anything unclear | spec.md |
| Which crate or module owns something, data shapes, history sent to the API | architecture.md |
| Reply parser, markers, format errors, read vs edit | reply_format.md |
| Controller, approvals, auto-reads, retries, caps, deny, stop, continue | turn_flow.md |
| Model-output failure log and auto-regenerate | failures.md |
| zapgui socket, zap error detection, shell runner | zap_integration.md |
| UI layout, chatbox, pending block, shortcuts, scroll caps | ui.md |
| Which UI file holds what | ui_files.md |
| Which controller file holds what | controller_files.md |
| Is a default final? Open questions | decisions.md |
| Fake model, manual test steps, running tests | testing.md |
| Old sessions | status_archive.md (rarely needed) |
## Rules
- todo.md is the user's list. You may tick items done. Don't add, remove or reword items
  unless asked.
- Record each session in status.md: short entry, newest on top. When the log passes about
  12 entries, move the oldest to status_archive.md.
- Don't invent behavior. If the docs don't cover it, ask.
- Values marked *(default)* can change. Check decisions.md first.
- Each fact lives in one doc. Link to it instead of repeating it. A new topic that fits
  nowhere gets its own doc and a row in the map above.
- The DeepSeek system prompt is handled by the user. The app loads it from a place the
  user controls. Don't write or edit prompts.
- Changes to zap itself are out of scope. Treat zap as a black box.
- Docs avoid the app's literal marker characters (the two-char zap marker and the two-char
  shell marker; see reply_format.md for their identities). Those are easy to miscopy into
  zap chains. Other plain symbols are fine, like the x used for interrupted turns and the
  gear for settings.
- Docs don't use backticks. Write prose, filenames and identifiers as plain text.