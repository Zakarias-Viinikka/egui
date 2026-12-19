# Zap and shell integration

## Zap socket (`app_core/src/zap_client.rs`)

- Socket: `/run/user/1000/zap.sock` (const; the user id is hardcoded). The socket only
  exists while zapgui runs. `connect()` tries it first; on failure it spawns
  `~/.local/bin/zapgui --hidden` (the path zapcli uses) and retries for up to 3 seconds.
  This mirrors zapcli's `connect_or_launch`. If zapgui dies during the launch, or the
  socket never appears, the error names the launch attempt and the child's status.
- Frame: `[kind: u8][length: u32 LE][UTF-8 bytes]`, max 16 MiB. The format is inlined in
  zap_client.rs, not taken from `zap_wire`, so a wire change there doesn't break the build.
  app_core does depend on `zap_wire` for `hidden`, used by the read copies.
- Request: kind `0x05` (ChainRun). The payload is `/tmp/ai_harness_scratch`, a newline,
  then the block. The first line is the working directory. It is a scratch folder the
  harness keeps empty; the model uses absolute paths.
- Response frames: `0x10` reply (append, then stop), `0x11` notice (own line), `0x12` stream
  open (ignore), `0x13` stream data (append), `0x14` stream clear (drop what has been
  collected so far), `0x15` close and `0x16` done (stop), `0x17` done-classified (decode
  the kind from the first char, then stop), and `0x20`-`0x29` reply-classified (append, then
  stop). EOF also ends it. Other kinds are ignored.
- `run_chain` and `send_request` read the same frame set. They must: zapgui answers a
  retry report with the stream frames, not a reply frame, and a reader that only knew the
  reply kinds would loop forever. EOF is not a way out either, because zapgui's cancel
  watcher holds a clone of the socket open.
- `run_chain` blocks, so the controller runs it on `spawn_blocking`. The result comes back
  through a channel tagged with an epoch, so Stop can orphan a running chain.
- zapgui does not copy its reports to the clipboard for a client whose peer process is not
  zapcli (it checks SO_PEERCRED). Since the harness connects directly, nothing it triggers
  lands on the clipboard; the result only comes back over the socket.

## Read or edit

`reply::is_read(block)`: every non-blank line starts with `cat`, `ls`, `head`, `tail`, `wc`,
`last`, `rg` or `t`. Reads auto-run; everything else waits for Approve. zapgui may still
show its own review window for an approved edit, per the user's whitelist.

## Where a read runs (`app_core/src/zap_read_copied_from_zapcli/`)

Reads do not go to zapgui. zap's wire has no read verbs: the chain parser knows create,
replace, overwrite, append, delete, zapmv, mkdir, rmdir, cargo, run, chmod, rename and
astgrep, and zapgui's text side only handles last, retry, copy-error, surfacereview and
overwrite. A read sent over the socket came back as `zapgui: got "..."`, the command
echoed with nothing run.

The harness now runs the six reads itself: cat, head, tail, wc, ls, t. The code is copied
from zapcli's `command_router/core_commands/` and `general_util/path_parsing.rs`, keeping
their messages, limits and `hidden.txt` checks. Relative paths resolve against
`/tmp/ai_harness_scratch`, the same folder zap runs chains in. The copies return the text
and drop zapcli's Line styling and clipboard copy. The module depends on `zap_wire` for
`HiddenSet`, so a change to zap's hidden rules reaches both sides; a change to zapcli's
verb bodies only shows up here when someone edits the copy.

`last` still goes to zapgui as a plain text Request frame (`0x01`), and gets a plain
classified reply back. `retry` also goes out as a text Request, but on zapgui's side it is
handled as a stream that stays open through the review window, so the harness sees stream
frames ending in a done-classified one when the reviewer decides. `rg` still goes as RgRun. Its body writes each file's path once, ending in a colon, with
that file's matches under it as line:text and context lines as line-text; -l keeps one
path per line and -c keeps one path:count per line.

Reads auto-run, so the model can read anything zap's `hidden.txt` doesn't hide, including
`~/.config/ai_harness/api_key`, and the content goes to DeepSeek. Adding that path to
`~/.config/zap/hidden.txt` closes it.

## Retry ids

zapgui names every failed chain it keeps a retry record for: the report ends with a line
zap-retry:<id> (the same trailer convention as fix_offer), where the id is
r<salt>-<seq>. The socket result handler takes that line off with
zap_wire::retry_id::split_report before the model sees the report, keeps the id on the
session and puts it into the To fix hint (`retry @r3f2a-7 2 5`). A retry the model writes
without an @id gets the session's id inserted after the word retry, so the right record
is picked when zapgui holds several; a retry that already names one is left alone.
zapgui accepts `retry @<id> [step numbers] [-N drops]` with an optional body after a
newline, and still accepts bare `retry 2 5` / `retry -2` when only one record exists.

## Zap error detection

`zap_client::is_error_report(report)` matches reports starting with
`zap: nothing was written`. A socket failure is reported as `zap error: <reason>` and also
counts as an error. Parse-failure and deny reports have no known shape yet, so they count
as success.

## Shell runner (`app_core/src/shell.rs`)

`run_block` runs the block as a fresh `bash -c` with `current_dir` set to
`/tmp/ai_harness_scratch`. Output (stdout and stderr together) is shown in the
`shell output` group. A non-zero exit code is appended to that output as `exit N`; a
clean exit adds no line, since it says nothing the output doesn't already say. No timeout
or output size limit yet (open in `decisions.md`).
