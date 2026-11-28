# Reply format and parser

Every model reply must be exactly one of:

1. Text only. No blocks.
2. One shell block.
3. One zap block.
4. One propose-pre-approval block. (Planned; not built yet.)
5. One list-pre-approvals block. (Planned; not built yet.)

Anything else (two blocks, text plus a block, an unclosed block) is a format error.

## Markers

The two active block markers are special Unicode characters defined once in reply.rs.
They are never written literally in these docs, because they look like ordinary symbols
and are easy to miscopy into a zap chain. Their identities:

- Zap marker: U+00A9 (COPYRIGHT SIGN), written twice in a row, alone on its own line.
- Shell marker: U+00A5 (YEN SIGN), written twice in a row, alone on its own line.

The literal bytes live only in reply.rs and in the system prompt the user writes for the
model. If you need the exact bytes for a chain, read reply.rs.

A marker alone on its own line opens a block; the same marker alone on its own line closes
it. Contents are raw text with no escaping. As an example a zap block is: the zap marker
on its own line, then the command body (which may be multi-line), then the zap marker on
its own line again. A shell block is the same shape with the shell marker.

Keep the markers as constants in one place so they are easy to change.

## Planned markers

The propose-pre-approval and list-pre-approvals blocks will each get their own marker
when built. They have not been chosen. When they are, define them in reply.rs and describe
them here by Unicode code point, never by typing the raw character into this file.

A propose-pre-approval block carries one shell command: the body is the exact command
the model wants pre-approved. A list-pre-approvals block has no body (open marker, close
marker, nothing between). Details of the flow are in turn_flow.md.

## Parsing rules

- A marker only counts when it is the only thing on its line (trim surrounding
  whitespace). Markers inside a line are ignored.
- Be lenient: if the model wrapped the block contents in triple backticks, strip them.
- An unclosed block is a format error. Never run it.
- A command reply contains no explanatory text outside the block. Shell blocks may carry
  # comments for a one-line reason.
- If the model wants to explain a plan, it sends a text-only reply first and the command
  in a later turn.
- Interrupted replies have no closing marker and are never executed.

## Classification

The parser returns one of: Text, Zap, Shell, FormatError. ProposePreApprove and
ListPreApprovals will be added when those blocks are built.

Zap blocks are further classified as read or not-a-read by reply.rs is_read: every
non-blank line must start with cat, ls, head, tail, wc or last. Anything else, including
an empty block, is an edit.

## On a format error

Nothing runs. See turn_flow.md for the automatic correction message and the cap.