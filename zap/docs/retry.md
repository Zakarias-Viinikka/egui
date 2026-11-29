# retry
Last updated: 2026-11-29

The retry subsystem rebuilds a chain from the last review's unapplied
steps. One slot in `terminal_router/retry.rs`, one verb in zapcli, and a
streaming handler in `route_requests.rs`.

## The record

`RetryRecord { steps: Vec<Step>, statuses: Vec<StepStatus> }`. One
global slot, `OnceLock<Mutex<Option<Arc<RetryRecord>>>>`, in
`zapgui/app_core/src/terminal_router/retry.rs`.

Written when:

- The UI confirms a chain, right after `writer::apply` returns.
- The UI clicks Deny All.
- The writer fails partway through a confirm (same call site, `Failed`
  statuses).
- `play_forward` fails before a chain exists: the parse succeeded but a
  step's file state was wrong. `handle_chain` and `handle_chain_run`
  both save a record with every step `Failed` before replying, so a
  retry can still be sent for a chain that never reached the window.

## Statuses

From `chain::report::StepStatus`:

- `Applied` — written. Not in the retry payload.
- `Marked` — user marked it for retry. In the payload.
- `Denied` — user said no. In the payload; a retry can attempt it.
- `Failed` — writer or play_forward failed on it. In the payload.
- `Pending` — never reached. Only used mid-flight.

## The verb

`retry` sends a `retry` request. `retry N` sends `retry N`.
`retry 2 5` sends `retry 2 5`. Handled by
`route_requests::handle_retry_stream`.

## Holding the socket open

A retry puts a chain in front of the reviewer, and the reviewer may take
minutes, so the retry connection has to stay open until the window
closes. `listener::handle_one` checks for a request whose first word is
`retry` after `try_stream` and before `route`, and sends it to
`handle_retry_stream`. That handler parses the arguments
(`parse_retry_args`), builds the chain (`build_retry`), then hands it to
`stash_and_report` — the same queue-wait-report tail `handle_chain` uses,
so both paths write a classified reply on every branch: applied, denied,
cancelled, timed out, replaced or superseded.

Before this, `handle_retry` queued the chain and answered `queued` at
once. The queued chain went into the pending slot with no `notify`
channel, because only `handle_chain` set one. Approving or denying it
therefore did nothing at all — `Chain::finish` found no sender — and the
socket carrying the request had already been closed. The client saw an
empty successful reply and no report. `route()` now refuses a retry with
"zapgui: retry needs the streaming path", which is unreachable in normal
operation and exists so the regression cannot come back silently.

The zap side was only half of it. A client that reads replies one frame
at a time has to know that a retry report arrives as stream frames
(`0x13` data, then `0x17` done-classified), not as a single reply frame.
The harness's plain-request path knew only the reply kinds and looped
waiting for more; it could not fall back on EOF either, because the
cancel watcher holds a clone of the socket. Both paths there now read
the same frame set a chain does.

Payload:

- `retry` with no args — every step whose status is not `Applied`.
- `retry N [M ...]` — exactly those steps (1-based, from the original
  chain), ignoring statuses.

`build_retry_chain` re-reads each file from disk via `play_forward`, so
the diff shown is against the file's current state. Nothing is applied
directly; the rebuilt chain goes into the same pending slot as any other
chain and shows the same review window.

## Dropping steps

`retry -N [M ...]` retries every unapplied step except the named ones.
Use it when a step that failed was already done in a previous chain, or
should be left out for any other reason. The reply says which steps were
dropped. The dropped steps aren't in the new chain at all — they aren't
reported as failed, denied, or marked.

`retry -N` on its own doesn't take a replacement body: a body replaces a
step you are retrying, and a dropped step is not retried.

Included and dropped numbers can be mixed on one line:
`retry 2 -5 <body>` resends every unapplied step, slot 2 with the new
body, slot 5 left out. Without a body the included numbers change
nothing and the dropped ones leave. A step named as both included and
dropped is refused.

## The failure hint

A failure sentence that names specific steps ("step 2 of 8 (...)") in a
chain of more than three steps ends with a "To fix:" paragraph telling
the AI what retry does, with the failed numbers filled in. It is added
by `report::with_retry_hint` in handle_chain, handle_chain_run and the
protected-file check, and by `report::build` for a failure after
Confirm. The review window's red line uses `build_without_hint`, and a
failed retry gets no hint because its steps are renumbered. The step
numbers are read from the sentence by `report::retry_hint`.

## Limits

A retry of a run or cargo step is refused: resend it as a chain. Runs
are streams, not file writes, and can't be replayed from the record.

A retry with an empty payload replies `zapgui: nothing to retry`.

