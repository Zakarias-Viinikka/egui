# Zap and shell integration

## Zap socket (`app_core/src/zap_client.rs`)

- Socket: `/run/user/1000/zap.sock` (const; the user id is hardcoded). zapgui must be
  running.
- Frame: `[kind: u8][length: u32 LE][UTF-8 bytes]`, max 16 MiB. The format is inlined, not
  shared with `zap_wire`, so there's no build-time coupling to zap.
- Request: kind `0x05` (ChainRun). The payload is `/tmp/ai_harness_scratch`, a newline,
  then the block. The first line is the working directory. It is a scratch folder the
  harness keeps empty; the model uses absolute paths.
- Response frames: `0x10` reply (append, then stop), `0x11` notice (own line), `0x13` stream
  data (append), `0x15` close and `0x16` done (stop). EOF also ends it. Other kinds are
  ignored.
- `run_chain` blocks, so the controller runs it on `spawn_blocking`. The result comes back
  through a channel tagged with an epoch, so Stop can orphan a running chain.

## Read or edit

`reply::is_read(block)`: every non-blank line starts with `cat`, `ls`, `head`, `tail`, `wc`
or `last`. Reads auto-run; everything else waits for Approve. zapgui may still show its own
review window for an approved edit, per the user's whitelist.

Reads auto-run, so the model can read anything zap's `hidden.txt` doesn't hide, including
`~/.config/ai_harness/api_key`, and the content goes to DeepSeek. Adding that path to
`~/.config/zap/hidden.txt` closes it.

## Zap error detection

`zap_client::is_error_report(report)` matches reports starting with
`zap: nothing was written`. A socket failure is reported as `zap error: <reason>` and also
counts as an error. Parse-failure and deny reports have no known shape yet, so they count
as success.

## Shell runner (`app_core/src/shell.rs`)

`run_block` runs the block as a fresh `bash -c` with `current_dir` set to
`/tmp/ai_harness_scratch`. The result (exit code, stdout, stderr) is shown in the
`shell output` group. No timeout or output size limit yet (open in `decisions.md`).
