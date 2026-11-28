# status_archive
Last updated: 2026-11-15

Historical session log. Each batch links to its detailed plan in
artifacts/ where one exists.

## 2026-11-12
Delivered from todo.md: protected files (chain/protected.rs,
protected.txt, menu section, docs/protected_files.md); the mixed
retry form retry 2 -5 <body> (slot 2 takes the body, slot 5 is
dropped, every other unapplied step is resent); the review window
selects the top block of the column on a new chain (first block of
the first folder group, not always step 1); arrow keys wrap at the
ends in both reviews; a gate stop and a confirm failure scroll the
failing block into view.

Batch plan: artifacts/32_implementation_plan.md.

## 2026-11-01
See artifacts/32_implementation_plan.md for the full batch. Headlines:
chain step preconditions read a chain-state overlay, not the disk, so
zapmv-then-overwrite and delete-then-create work in one paste; live
writer; play_forward uses an empty hidden set so unit tests never read
hidden.txt; delete-then-create on the same path shows as one block;
Enter in the chain review acts as Confirm or Allow; arrow keys cycle
the shown block; a chain that fails with one overwrite on a missing
file offers y to swap it to create; BannerKind::Move, chmod banner,
flat special-verb border; ls copies to the clipboard; Escape closes
the whitelist menu.

## 2026-10-27
See artifacts/27_oct_preplan.md. Headlines: zaprm renamed to delete;
retry -N drops steps, mixed with retry N as retry 2 -5 <body>;
quoted paths for the built-ins and for the body verbs; noext token in
extensions.txt; zap p sends cwd and raises the running zapcli; build
scripts pkill both binaries before install; cl is an alias for cls;
parse repair offers a corrected chain on y; exec/run spawn resolves
the program through bash -lc first; blocks column is a scroll area
grouped by folder; click guards removed; single-pane view when one
side of a step is empty.

## Earlier
The 18-step plan at artifacts/implementation_plan_2026-10-16.md is
the origin of the current code shape. Steps 1-18 delivered: chains
play forward in memory with all-or-nothing writes; move detection
across the whole chain; two thresholds for edit-vs-replace; syntax
colouring for Rust and TOML; review window with Verify / Mark /
Allow / Deny and the edit-title pen; whitelist with single-file
entries; hidden paths; extensions allowlist; retry and its shapes;
rename and astgrep verbs; right-click copy menu; word-wrap in the
input line; head and tail copy to the clipboard; unknown-verb
message; report cap.

Work before 2026-10-16 is only in git history.

## Where the detailed plans live
artifacts/ holds the batch plans.
- artifacts/implementation_plan_2026-10-16.md - the 18-step main plan.
- artifacts/31_implementation_plan.md - the batch delivered on
  2026-11-01.
- artifacts/32_implementation_plan.md - the batch delivered on
  2026-11-12.
- artifacts/27_oct_preplan.md - the pre-plan for the 27 Oct batch.

The rest of artifacts/ is older discussions and plans, kept as
history. Do not treat them as current.
