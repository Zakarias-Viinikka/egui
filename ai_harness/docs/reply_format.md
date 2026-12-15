# Reply format and parser

Every model reply is either text alone, or a header followed by exactly one block
followed by an optional footer. The block is one of shell, zap,
propose-pre-approval, list-pre-approvals, websearch, subagent start, subagent talk.

Anything else is a format error: two blocks, an unclosed block, mismatched markers.

## The memory section

Every reply carries one, text or block: the literal tag <memory> alone on its own line,
the summary of what the model figured out this turn, then the tag again on its own
line. A reply with no memory section, an unclosed one, an empty one or two of them is a
memory error: the parser returns MemoryError, and the app asks for the same reply once
with the section added. See turn_flow.md. The section may sit anywhere: above the text,
between header and block, or after
the block as footer position. The parser strips it before looking for markers, but the
full reply, section included, stays in the saved turn and therefore in the history sent
to the model next turn.

## Markers

Four of the five block markers are special Unicode characters defined once in reply.rs.
They are never written literally in these docs, because they look like ordinary symbols
and are easy to miscopy into a zap chain. Their identities:

- Zap marker: U+00A9 (COPYRIGHT SIGN), written twice in a row, alone on its own line.
- Shell marker: U+00A5 (YEN SIGN), written twice in a row, alone on its own line.
- Propose marker: U+20AC (EURO SIGN), written twice in a row, alone on its own line.
- List marker: U+00A7 (SECTION SIGN), written twice in a row, alone on its own line.
- Websearch marker: the literal tag <websearch>, alone on its own line. An ordinary
  tagged line rather than a special character, so it reads as what it does.

The literal bytes live only in reply.rs and in the system prompt the user writes for the
model. If you need the exact bytes for a chain, read reply.rs.

A marker alone on its own line opens a block; the same marker alone on its own line closes
it. Contents are raw text with no escaping. As an example a zap block is: the zap marker
on its own line, then the command body (which may be multi-line), then the zap marker on
its own line again. A shell block is the same shape with the shell marker.

Keep the markers as constants in one place so they are easy to change.

## Subagent blocks and deliberate replies

A subagent block is the only one with its own number on the closing line:
<subagent start N> or <subagent talk N> alone on its line opens it, and
<subagent end N> alone on its line with the same N closes it. The body is the
task (start) or the message (talk). A mismatched number, a missing end, an empty
body or more than one pair is a format error. The two lines are ordinary tagged
lines like <websearch>, and a header and footer around the pair are kept as for
any other block.

A subagent can write a deliberate reply to the chat that started it: the literal
tag <deliberate reply> alone on a line, the text, then the tag alone on a line
again. It may write several, alongside text or a block, and an odd number of
tags is a format error. The parser pulls the sections out and strips them before
looking for blocks, so the rest of the reply parses as usual and the card shows
only the rest; the saved reply keeps the sections. Each section's text reaches
the parent as a user message labelled with the subagent's number.

## Block bodies

A propose-pre-approval block carries one shell command: the body is the exact command
the model wants pre-approved. A list-pre-approvals block has no body (open marker, close
marker, nothing between). Details of the flow are in turn_flow.md.

A websearch block carries one research prompt: the body is the prompt the model wants
Tavily to search the web for, in whatever words it wrote. An empty body is a format
error, not a block, since there is nothing to search for. Details of the flow are in
turn_flow.md.

## Parsing rules

- A marker only counts when it is the only thing on its line (trim surrounding
  whitespace). Markers inside a line are ignored.
- Be lenient: if the model wrapped the block contents in triple backticks, strip them.
- An unclosed block is a format error. Never run it.
- Text before the opening marker is the header; text after the closing marker is the
  footer. Both are optional, both can be empty, both are shown in the pending block
  while the user decides.
- Shell blocks may carry # comments inside the body for a one-line reason.
- A websearch block's body is free text, so nothing inside it is read as a marker.
  It is the one block whose contents are not a command.
- If the model wants to explain a plan, it sends a text-only reply first and the command
  in a later turn.
- Interrupted replies have no closing marker and are never executed.

## Classification

The parser returns a struct with an optional header, one of Text, Zap, Shell,
ProposePreApprove, ListPreApprovals, WebSearch, SubagentStart, SubagentTalk,
MemoryError, FormatError, and an optional footer. MemoryError is a reply rejected only for its memory section; it is checked before
the block markers are looked for.

Zap blocks are further classified as read or not-a-read by reply.rs is_read: every
non-blank line must start with cat, ls, head, tail, wc, last, rg or t. Anything else,
including an empty block, is an edit. Of those, cat, ls, head, tail, wc and t run in the
harness itself; last, retry and rg go to zapgui. See zap_integration.md.

## On a format error

Nothing runs. See turn_flow.md for the automatic correction message and the cap.