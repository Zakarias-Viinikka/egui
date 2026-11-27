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
| Storage | One JSON file per chat in `<XDG_DATA_HOME or ~/.local/share>/ai_harness/chats/<id>.json` |
| API key | `<config>/ai_harness/api_key` (mode 0600). `DEEPSEEK_API_KEY` is a fallback. |
| Crate split | See `architecture.md` (proposal) |

## Decided

- The DeepSeek system prompt is written and stored by the user, not in this project.
- Zap is a black box. Changes to zap are separate work.
- A turn is one user message plus its reply (a struct, not a flat list).
- `current` is `Option<Chat>`. No chat is open at startup or after deleting the current
  one; the main pane is empty then.
- Full history is sent on every request.
- The zap socket client inlines the frame format. The scratch working folder is
  `/tmp/ai_harness_scratch`. Details in `zap_integration.md`.
- Fake responses stay on until the API key is wired (`USE_FAKE_RESPONSES` in `deepseek.rs`).
  See `testing.md`.
- UI decisions (shortcuts, scroll caps, focus) are in `ui.md`.

## Open (ask the user, don't guess)

1. **Shell timeouts and output size limits** for runaway commands or huge output.
2. **Typing while streaming:** is the chatbox disabled, or does typing trigger Stop?
   (Today the chatbox accepts input and Enter is ignored while busy.)
3. **Where the system prompt file lives** and how the app finds it.
4. **Zap error counter reset:** built to reset on a successful report and on any user
   message. Confirm.
5. **Corrected edit after a zap error:** it needs approval today. Should it auto-run?
6. **Deny:** it sends "denied, not run" immediately today. Should it open the chatbox first
   so the user can give a reason, as `turn_flow.md` describes?