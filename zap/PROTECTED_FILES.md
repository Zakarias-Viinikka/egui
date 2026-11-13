# PROTECTED FILES

Last updated: 2026-11-12

A protected file is one the AI may edit only when you are looking. It
ignores the whitelist and can't ride along with other edits. The use
case is a file like HUMAN_DECISIONS.md: a safe place the AI can write to,
but only in a paste of its own, with the review window open.

Code: `zapgui/app_core/src/chain/protected.rs`. Config:
`protected.txt` in the zap config folder (`~/.config/zap`, or
`$XDG_CONFIG_HOME/zap`). Managed from the "Protected files" section of
the zapgui menu, or by editing the file by hand.

## Entries

One per line, `#` comments and blank lines ignored. Three shapes:

- An absolute path: protects that path and everything below it.
- `~/path`: same, from the home folder.
- A bare name with no slash: protects every file with that name at any
  depth, ignoring case, whatever its extension. `HUMAN_DECISIONS`
  covers `HUMAN_DECISIONS.md`, `human_decisions.txt` and
  `HUMAN_DECISIONS`. It does not cover `HUMAN_DECISIONS_2.md`: the name
  must be followed by a dot or end.

The menu refuses `/`, `~`, the home folder itself, paths containing
`..`, and relative paths with a slash.

## What it does

1. A step on a protected path always needs eyes, even inside a
   whitelisted folder. A protected path is treated as outside the
   whitelist, so every step that touches it is shown in the review
   window. An auto-apply never happens for it.
2. A chain that touches a protected file may only touch protected
   files. Otherwise nothing is written and the failure sentence names
   the offending step and the protected file, for example: `step 2 of 2
   (replace /x/b.md) touches /x/b.md, but this chain also edits the
   protected file /x/HUMAN_DECISIONS.md; send protected files in a paste
   of their own`. The chain is saved for `retry`, so `retry -2` resends
   it without the offending step.
3. A move or rename counts both ends. An astgrep step counts every file
   it rewrites.

Hidden still wins over everything: a hidden path is refused before any
of this runs.

## Where it is checked

- `handle_chain` and `handle_chain_run` in `route_requests.rs` run the
  isolation check right after play-forward and before the "needs eyes"
  split.
- `handle_retry` runs the isolation check on the rebuilt chain. A retry
  always goes to review, so rule 1 holds without extra work.
- `handle_overwrite` is a one-step chain, so it can only trip rule 1.
- `steps_that_need_eyes_protected` in `play.rs` is the "needs eyes"
  function with the protected set; `steps_that_need_eyes` calls it with
  an empty set so existing tests and callers behave as before.

## Limits

- Protection stops auto-apply and ride-alongs. It does not stop you from
  confirming; the point is that you see it.
- The edit-title pen (`replan_with_target`) does not re-run the
  isolation check. Retargeting a create or zapmv onto a protected path
  in the review window is your own decision, so it is not blocked.
- `protected.txt` is read on every chain, so a change in the menu
  applies to the next chain without restarting zapgui.
