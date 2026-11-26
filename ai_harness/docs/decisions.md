# Decisions

## Defaults (change freely, note it here)

| Item | Default |
|---|---|
| Zap / shell markers | `©©` and `¥¥` |
| Zap error retry cap | 3 in a row |
| Format error cap | 3 in a row (decided) |
| Read chain cap | 10 requests in a row (decided) |
| Empty denial | Sends "denied, not run" |
| Thinking snippet interval | About 1.5 seconds |
| Paste-as-attachment threshold | About 1,000 characters |
| Storage | One JSON file per chat in `<XDG_DATA_HOME or ~/.local/share>/ai_harness/chats/` |
| API key | `<config>/ai_harness/api_key` (mode 0600). `DEEPSEEK_API_KEY` is a fallback. |
| Crate split | See `architecture.md` (proposal) |

## Decided in discussion

- The DeepSeek system prompt is written and stored by the user, not in this project.
- Zap is a black box. Changes to zap are separate work.
- A turn is one user message plus its reply (a struct, not a flat list).
- `current` is `Option<Chat>`. No chat is current by default (startup, and after removing the current chat). The main pane is empty in that state.
- Delete on the current saved chat, and on the current unsaved chat, both drop back to no chat.
- Enter sends in the chatbox. Approve from the keyboard is Ctrl+Space, not Enter.
- Ctrl+Space approves the pending action when one is present; otherwise it sends "continue".
- Ctrl+S stops a streaming reply.
- Approve on a Zap block runs the chain through zapgui and sends the report back to the model automatically. No manual copy.
- The chain payload's working directory is `/tmp/ai_harness_scratch`, a scratch folder the harness keeps empty.
- The zap socket client inlines the frame format (kind byte, then a u32 little-endian length, then UTF-8). No build-time coupling to zap_wire.
- Fake responses until the API key is wired: `USE_FAKE_RESPONSES` const in `deepseek.rs`. Replies cycle through text, zap block, shell block, and broken so the parser and dispatch flow all exercise without an API call.
- Esc denies the pending block, or dismisses shell output, when either is showing. No Esc shortcut exists for anything else.
- Ctrl+Space sends pending shell output when a shell output group is showing (after pending block, before the "continue" fallback).
- Full history is sent to the model on every request, one assistant message per turn. The main pane and the history view both show `context: N turns`.
- Format errors auto-correct: the controller sends the error text back to the model with "One block per message, and no text alongside a block. Resend." Up to 3 in a row before stopping. Any text, zap or shell reply resets the count. A user-typed message also resets it.
- Open items 1, 2 and 4 below are now decided; see the entries above.

## Open (ask the user, don't guess)

1. **Shell timeouts and output size limits** for runaway commands or huge output.
2. **Typing while streaming:** is the chatbox disabled, or does typing trigger Stop?
   (Currently the chatbox accepts input; Enter is ignored while streaming.)
3. **Where the system prompt file lives** and how the app finds it.
4. **Zap error counter reset:** assumed to reset on a successful zap result.
