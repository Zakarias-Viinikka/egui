# Turn flow

The model does one thing at a time. Each turn is based on the actual result of the
previous one.

## Text-only reply

The chain stops and waits for the user. The user types a reply, or presses **Continue**,
which sends a short "continue" message meaning "I approved that, give me your next thing."

## Zap block: read

- Auto-runs with no approval.
- The result goes straight back to the model, and the next reply arrives automatically.
- The turn is shown in the right column with the auto-run border.
- **Cap: 10 read requests in a row** (requests, not files; one request for five files
  counts as 1). At the cap the chain stops and waits for the user.
- The counter resets when a non-read turn arrives (text, edit, shell), when the user sends
  a message, or on Continue. Continue also lets the chain keep going.

## Zap block: not a read (e.g. an edit)

1. The app shows a preview of the command.
2. **Approve (Enter):** it runs, and the result (success or zap's error text) goes straight
   back to the model. The next reply arrives automatically.
   - If zap returned an error, the model retries automatically. No new approval needed,
     because it is part of what the user already approved.
   - **Cap: 3 consecutive zap errors** *(default)*, then stop and wait for the user.
3. **Deny:** the chatbox opens so the user can say why. What they type is sent to the model
   as their reply, along with the fact that the command was not run. If the user denies and
   sends nothing, the app sends a bare "denied, not run" *(default)*.

The next reply after a zap result may be another command. That command still needs
approval unless it is an auto-run read.

## Shell block

1. The app shows a preview. Each shell block is self-contained and starts with its own `cd`,
   so the preview shows exactly where it runs. No working-directory state; every block is a
   fresh process.
2. **Approve (Enter):** it runs and the output is shown to the user.
3. The model does **not** see the output automatically. The user chooses: send the output
   (copy it into a message), type their own message, or do nothing.
4. Shell commands are never retried automatically.
5. **Deny:** same as zap. The chatbox opens, and the user's text goes to the model along
   with the fact that the command was not run.

## Format errors

When a reply is a format error, nothing runs and the app automatically sends the model a
short correction message (for example: "One block per message, and no text alongside a
block. Resend."). **Hard cap: 3 in a row**, then the app stops and waits for the user. The
counter resets after a valid reply.

## Stop

- Cancels the in-flight request and any auto-read chain, then focuses the chatbox.
- The user then types a correction as a normal message. No regenerate, no rewind.
- The interrupted reply is kept in history, flagged as interrupted, and never executed.

## Continue

A shortcut that sends a "continue" message. It also resets the read-chain counter.

## Counters at a glance

| Counter | Cap | Resets on |
|---|---|---|
| Reads in a row | 10 | non-read turn, user message, Continue |
| Zap errors in a row | 3 *(default)* | successful zap result *(assumed; confirm)* |
| Format errors in a row | 3 | a valid reply |
