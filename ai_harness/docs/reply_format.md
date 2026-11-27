# Reply format and parser

Every model reply must be exactly one of:

1. Text only. No blocks.
2. One shell block.
3. One zap block.

Anything else (two blocks, text plus a block, an unclosed block) is a **format error**.

## Markers

```
©© = zap
¥¥ = shell
```

The marker alone on its own line opens a block, and the same marker alone on its own line
closes it. Contents are raw text with no escaping.

```
©©
<zap command, may be multi-line>
©©
```

```
¥¥
cd ~/game && cargo build
¥¥
```

Keep the markers as constants in one place so they are easy to change.

## Parsing rules

- A marker only counts when it is the only thing on its line (trim surrounding
  whitespace). Markers inside a line are ignored.
- Be lenient: if the model wrapped the block contents in triple backticks, strip them.
- An unclosed block is a format error. Never run it.
- A command reply contains no explanatory text outside the block. Shell blocks may carry
  `#` comments for a one-line reason.
- If the model wants to explain a plan, it sends a text-only reply first and the command in
  a later turn.
- Interrupted replies have no closing marker and are never executed.

## Classification

The parser returns one of: Text, Zap, Shell, FormatError.

Zap blocks are further classified as **read** or **not a read** (edit) by
`reply::is_read`: every non-blank line must start with `cat`, `ls`, `head`, `tail`, `wc` or
`last`. Anything else, including an empty block, is an edit.

## On a format error

Nothing runs. See `turn_flow.md` for the automatic correction message and the cap.
