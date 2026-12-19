# spec
Last updated: 2026-12-19

zap lets an AI edit code and run commands while you review every write
before it lands.

Two binaries share a wire protocol. zapgui is a diff reviewer, hidden
at startup until something needs the user's eyes. zapcli is a fake
terminal the AI talks to. They communicate over a Unix socket at
/run/user/1000/zap.sock. A shared crate, zap_wire, holds the wire
protocol, the chain parser and the config readers.

## Why zapcli is not a shell
A shell would execute whatever it read. A mangled heredoc, a stray
backtick, a variable that expands into a command - all of those run.
zapcli reads the input itself, so nothing in the text can execute.
Whatever the AI sends either parses as a command zapcli understands,
or fails with a message.

## What you can do
- Read files: ls, cat, head, tail, read, wc. Search with rg; browse
  with t.
- Read from zapgui's memory: last (what zapgui last wrote), retry
  (the last review's unapplied steps).
- Send a chain (a paste) that edits files. Every write goes through
  zapgui's review unless the file is inside a whitelisted folder and
  is not a sensitive type.
- Run cargo in the current folder, or run a file, with the output
  streaming into a bottom pane.
- Copy the result: anything that lands on the clipboard is what the
  AI reads when you paste back.

## The shape of work
- The AI writes a chain. One paste per action. The verbs are create,
  replace, overwrite, append, delete, zapmv, mkdir, rmdir, chmod,
  rename, astgrep rename. See docs/chain_grammar.md.
- zapcli parses it. Bad syntax, hidden paths, absolute-path
  violations fail before anything leaves zapcli.
- zapgui plays the chain forward in memory, so a failed step means
  nothing was written. Then it either auto-applies (whitelisted, safe)
  or shows you the review window.
- You Confirm or Deny. Confirm writes every unmarked step. Mark skips
  a step. Deny All writes nothing and makes the whole chain the retry
  payload.
- What you decided lands on the clipboard as a plain sentence, so the
  AI sees it when you paste back. A chain sent by a client other than
  zapcli (ai_harness connects directly) gets no clipboard copy; the
  report only goes back over the socket. The classification underneath
  it is for code, not for reading; see docs/reply_format.md.

## What zap does not do
- Execute arbitrary shell commands. Only cargo (allow-listed
  subcommands) and one file (run), and only from a chain's last step
  or as a standalone command gated by trust.
- Act as a browser or a general editor. Zapgui views files; it does
  not edit them. The edit-title pen renames a pending step's target
  before it is written; it does not edit file content.
- Read or write anything under a hidden path. Ever. Hidden wins over
  whitelist, protected, everything.
