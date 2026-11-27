# Testing

## Automated

- `c t` runs `cargo test --workspace`. `c c` and `c b` run the tests after a successful
  check or build (`local_cargo.sh`).
- Covered: the reply parser and `is_read` (12 tests at the last run). Not covered: the
  controller, the caps and the UI.

## Fake model

`USE_FAKE_RESPONSES` in `deepseek.rs` replaces the API with scripted replies. The sidebar
Fake button lists the triggers; clicking one fills the chatbox, then press Enter. Send a
trigger as the whole message, in a chat opened with New chat +. The scenario sticks to a
chat, so start a new one between tests. With no trigger, replies cycle through text, zap
create, shell and a broken block. A denial gets a plain text reply.

`FAKE_TRIGGERS` in `deepseek.rs` is the one table behind the menu, the `help` reply and the
reply logic (`fake_reply`). A new trigger needs a line there and a match arm.

| Trigger | What you should see |
|---|---|
| `help` | The trigger list as text |
| `text` | A plain text reply |
| `read` | No approval box, a "zap running..." spinner, then text. The turn shows `N · read` with a border. |
| `readloop` | Reads chain on their own. After 10, the next doesn't run and a red message shows. Ctrl+Space carries on. |
| `edit` | Approval box, then text after approval. Not marked as a read. |
| `long` | Pending edit with a 20-line body, so the scroll area shows |
| `baderr` | Approve, zap fails, the report is auto-sent (amber "auto-sent" line), the model asks again. The 3rd failure shows a red message. |
| `errfix` | The same failure and auto-sent report, then a corrected `create` waiting for approval |
| `shell` | A shell block, then shell output after approval |
| `broken` | Three auto-sent format corrections, then a red message |
| `brokenonce` | One correction, then a normal reply |
| `slow` | A long slow stream, for Ctrl+S |

zapgui must be running for anything that runs a chain. Writes under `/tmp/ai_harness_scratch`
probably open a zapgui review window unless the folder is whitelisted. `create` file names
are unique per run, so tests repeat cleanly.

## Other manual checks

- **Chats:** the first message saves a chat. Rename by double-click or right-click. Delete
  asks Yes/No. The chat is still there after a restart.
- **Settings:** the ⚙ window saves the key to `~/.config/ai_harness/api_key` with mode 0600.
- **Pending block:** Ctrl+Space approves, Esc denies.
- **History:** clicking a right-column row shows that turn with Go back.
