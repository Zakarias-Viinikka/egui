# Turn flow

The model does one thing at a time. Each turn is based on the actual result of the
previous one. Everything the app sends back (zap report, denial, shell output, correction,
"continue") is a plain user message in the next turn.

## Text-only reply

The chain stops and waits. The user types a reply or presses Continue (Ctrl+Space with
nothing pending), which sends "continue".

## Zap read

- Auto-runs with no approval. Read or edit is decided by `reply::is_read`.
- The report goes straight back and the next reply arrives automatically. The turn is
  marked `auto`.
- **Cap: 10 reads in a row** (requests, not files). The 11th is not run; a red message
  shows and the chain waits. Continue lets it go on.
- Resets on a non-read reply, any user message (including Continue and deny), and
  new/select/delete chat.

## Zap edit (not a read)

1. The app shows the pending block.
2. **Approve:** it runs through zapgui and the report (success or error) goes back
   automatically.
   - On a zap error the report is sent with no extra approval. The model's corrected edit
     still needs approval (open question in `decisions.md`).
   - **Cap: 3 zap errors in a row** *(default)*. The 3rd is not sent; a red message shows
     and the chain waits. Resets on a successful report and on any user message.
3. **Deny:** currently sends "denied, not run" immediately. Planned: the chatbox opens so the
   user can say why, and an empty denial sends the bare sentence (see `decisions.md`).

The next reply may be another command. It still needs approval unless it is a read.

## Shell block

1. The app shows the pending block. Each block starts with its own `cd` and runs as a fresh
   process, so the preview shows where it runs.
2. **Approve:** it runs and the output is shown to the user.
3. The model does **not** see the output automatically. The user sends it (Ctrl+Space or
   Send to model), dismisses it (Esc), or types their own message.
4. Never retried automatically.
5. **Deny:** same as zap.

## Format errors

Nothing runs. The app sends "Format error: <reason>. One block per message, and no text
alongside a block. Resend." **Cap: 3 in a row**, then a red message and the chain waits.
Resets on any valid reply and any user message.

## Stop

Aborts the in-flight request and ignores the result of a running zap chain (the chain
itself still finishes in zapgui). The partial reply stays on screen, is not stored in
history and is never executed. Not built: flagging interrupted replies in history, focusing
the chatbox after Stop.

## Continue

Sends "continue" and resets every counter.

## Counters

| Counter | Cap | Resets on |
|---|---|---|
| Reads in a row | 10 | non-read reply, any user message, chat change |
| Zap errors in a row | 3 *(default)* | successful report, any user message |
| Format errors in a row | 3 | any valid reply, any user message |