# Decisions
## Defaults (change freely, note it here)
| Item | Default |
|---|---|
| Zap / shell markers | The two-character markers defined in reply.rs (see reply_format.md) |
| Zap error retry cap | 3 in a row |
| Format error cap | 3 in a row (decided) |
| Read chain cap | 10 requests in a row (decided) |
| Empty denial | Sends "denied, not run" |
| Thinking snippet interval | About 1.5 seconds |
| Paste-as-attachment threshold | About 1,000 characters |
| Storage | One JSON file per chat in <XDG_DATA_HOME or ~/.local/share>/ai_harness/chats/<id>.json |
| API key | <config>/ai_harness/api_key (mode 0600). DEEPSEEK_API_KEY is a fallback. |
| Gemini API key | <config>/ai_harness/gemini_api_key (mode 0600). GEMINI_API_KEY is a fallback. |
| Gemini thinking | includeThoughts on, thinkingLevel HIGH. The model's own default is MINIMAL, which spends nothing and returns no summaries. |
| Crate split | See architecture.md (proposal) |
| System prompt file | <config>/ai_harness/system_prompt.md, edited from the Settings text area |
| Default pre-approved commands | <config>/ai_harness/pre_approved_defaults.json, edited from the Settings window |
## Decided
- The DeepSeek system prompt is written and stored by the user, not in this project.
- Zap is a black box. Changes to zap are separate work.
- A turn is one user message plus its reply (a struct, not a flat list).
- At startup exactly one tab opens: the chat that was in front when the app last
  closed if it still exists, and the newest saved chat otherwise. The other chats that
  were open are not remembered. With no saved chats the main pane says no chat is open.
  After deleting the current chat the main pane is empty the same way. Ctrl+N opens a
  new chat.
- Full history is sent on every request.
- The zap socket client inlines the frame format. The scratch working folder is
  /tmp/ai_harness_scratch. Details in zap_integration.md.
- Fake responses stay on until the API key is wired (USE_FAKE_RESPONSES in deepseek.rs).
  See testing.md.
- UI decisions (shortcuts, scroll caps, focus) are in ui.md.
- Deny opens an inline reason box in the pending block; Ctrl+Space or Enter sends the deny,
  Esc cancels the box. Details in ui.md and turn_flow.md.
- Interrupted replies are saved with interrupted = true; the partial text goes in
  reply. The turn list shows a x after the turn number. Details in ui.md and turn_flow.md.
- Esc or Ctrl+S interrupts a running shell block (SIGINT to its process group, like Ctrl+C).
  Details in turn_flow.md.
- No shell timeout and no output-size cap. Interrupting a runaway command is the user's
  job (Esc or Ctrl+S); deciding what output to forward to the model is the user's job.
  Details in turn_flow.md.
- Text typed while the app is busy is held, not dropped. Enter while streaming, a shell or
  a zap chain is running stores what is in the chatbox as the approval note, clears the
  chatbox, and leaves the run alone: the stream is not stopped and no request starts. The
  note is appended to whatever the app sends to the model next, and a manual send carries
  it too, since that is whatever goes next. If the turn ends with nothing sent, the note
  stays in the bottom panel with an x that puts it back in the chatbox. Ctrl+S still
  interrupts as it did. Details in turn_flow.md and ui.md.
- After a zap error report goes back, the model's next zap block auto-runs without harness
  approval. zapgui still shows the diff, so the second review gate does the work. The
  3-in-a-row zap error cap still applies. Details in turn_flow.md.
- No per-read summary in the turn list. The label stays N (dot) read; the file or chain is
  not named. The dim label and thin grey border stay.
- Pre-approved shell commands are a per-chat list of exact commands. The list persists with
  the chat and is not shared between chats. No cap on auto-approved runs. Created by
  AI proposal (one command per propose block). Removable via a manage UI in the main
  pane. A normal shell block whose
  command matches an entry (byte-exact after trimming outer whitespace) runs and its
  output auto-sends as the next user message. Details in turn_flow.md and reply_format.md.
- Text above a block is a header; text below the closing marker is a footer. Both are
  shown in the pending block above and below the command.
- The pending block fills the central pane while it exists. Sidebar, right column and
  chatbox stay.
- Copy reply button in the main pane and the history view.
- Ctrl+Shift inserts a linebreak in the chatbox. Plain Enter sends. Ctrl+Space with text
  in the chatbox sends the text; with an empty chatbox it sends "continue".
- Regenerate is a button in the main pane's top row, not a shortcut. It redoes the last
  reply in place: the turn and its user message stay, only the reply is streamed again.
  Details in turn_flow.md and ui.md.
- Gemini quota usage is not displayed. Reading how much is left from Google needs OAuth,
  a Cloud project and an IAM role, which an API key alone doesn't give, and the numbers
  are per project and unpublished. A 429 naming a per-day quota is reported in the chat
  as used up; nothing is hardcoded or predicted.
## Open (ask the user, don't guess)
None currently open.