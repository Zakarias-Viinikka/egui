# Testing

## Automated

- `c t` runs `cargo test --workspace`. `c c` and `c b` run the tests after a successful
  check or build (`local_cargo.sh`).
- Covered: the reply parser and `is_read` (15 tests at the last run; the websearch block
  added three). Not covered: the controller, the caps, the UI, the websearch runner, the
  retry routing and the rg routing.

## Fake model

`USE_FAKE_RESPONSES` in `deepseek.rs` replaces the API with scripted replies. The sidebar
Fake button lists the triggers; clicking one fills the chatbox, then press Enter. Send a
trigger as the whole message, in a chat opened with New chat +. The scenario sticks to a
chat, so start a new one between tests. With no trigger, replies cycle through text, zap
create, shell and a broken block. A denial gets a plain text reply.

`FAKE_TRIGGERS` in `deepseek.rs` is the one table behind the menu, the `help` reply and the
reply logic (`fake_reply`). A new trigger needs a line there and a match arm. run_fake
appends a memory section to every non-empty reply so the parser accepts it; a trigger
that is meant to break the format still breaks it.

| Trigger | What you should see |
|---|---|
| `help` | The trigger list as text |
| `text` | A plain text reply |
| `read` | No approval box, a "zap running..." spinner, then text. The turn shows `N · read` with a border. |
| `readloop` | Reads chain on their own. After 35, the next doesn't run and a red message shows. Ctrl+Space carries on. |
| `edit` | Approval box, then text after approval. Not marked as a read. |
| `long` | Pending edit with a 20-line body, so the scroll area shows |
| `baderr` | First block needs approval. Approve it. Zap fails, the error report is auto-sent (amber line), and the model's next block auto-runs to the cap after the first. After 3 failures a red message shows. |
| `errfix` | First block needs approval. Approve it. Zap fails, the error report is auto-sent, then the corrected `create` auto-runs |
| `shell` | A shell block, then shell output after approval |
| `propose` | Pre-approve pending block. Approve adds the command to the chat's list; approving it again sends "already approved" back |
| `run` | Shell block with the propose command. Auto-runs if it's in the chat's list; otherwise a pending Shell block |
| `list` | Replies "none" or the chat's pre-approved commands, one per line |
| `broken` | Three auto-sent format corrections, then a red message |
| `brokenonce` | One correction, then a normal reply |
| `slow` | A long slow stream, for Ctrl+S |
| `reasononly` | Reasoning only, no text. The app auto-forwards the reasoning back as a user message. Second one in a row shows a red cap message. |

The websearch block has no fake trigger, because the answer comes from Tavily rather than
from the fake model. Test it by hand with a real key: have the model send a
websearch block, approve it, and check that the answer arrives as a new turn labelled
web search. Without a Tavily key, approving it shows
"no Tavily API key set" and nothing is sent.

zapgui must be running for anything that runs a chain. Writes under `/tmp/ai_harness_scratch`
probably open a zapgui review window unless the folder is whitelisted. `create` file names
are unique per run, so tests repeat cleanly.

## Other manual checks

- **Chats:** the first message saves a chat. Rename by double-click or right-click. Delete
  asks Yes/No. The chat is still there after a restart.
- **Settings:** the ⚙ window saves the key to `~/.config/ai_harness/api_key` with mode 0600.
- **Pending block:** Ctrl+Space approves, Esc denies.
- **History:** clicking a right-column row shows that turn with Go back.
