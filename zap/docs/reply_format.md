# reply_format
Last updated: 2026-11-28

Every zapgui reply is a pair: a body and a category. The body is
whatever the user sees and whatever lands on the clipboard. The
category is a byte on the frame, not a prefix in the text.

## Why
The body alone means the caller has to parse English to know what
happened. The category says it directly. It lets a future direct
client pick a policy without reading the sentence: Denied means the
human said no; Cancelled means they moved on without deciding;
Failed means a step did not line up with the file.

The category never appears in the body. A client that ignores the
category gets exactly the text it got before classification existed.

## The categories
Chain outcomes (a paste that edits files, handled by handle_chain and
handle_chain_run):
- Applied - reviewer confirmed, every step written.
- Partial - reviewer confirmed with some steps marked.
- Whitelisted - auto-applied, no review.
- Denied - reviewer clicked Deny All.
- Failed - play-forward failed, a protected-file clash, a writer
  failure, or a handler-side error before the reviewer acted.
- ParseError - the chain body did not parse.
- Cancelled - a Cancel frame closed the wait before the reviewer
  decided.
- Timedout - the 600-second window expired.

Single-shot replies (last, rg, error, retry, surfacereview,
copy-error, focus, menu):
- Ok - worked.
- Error - did not work. Bad path, hidden path, bad shape. A retry
  whose rebuilt body fails to parse is ParseError instead; every
  other retry failure is Error.

## The wire
Each category is its own FrameKind byte:
ReplyOk = 0x20, ReplyError = 0x21, ReplyApplied = 0x22,
ReplyPartial = 0x23, ReplyWhitelisted = 0x24, ReplyDenied = 0x25,
ReplyFailed = 0x26, ReplyParseError = 0x27, ReplyCancelled = 0x28,
ReplyTimedout = 0x29.

StreamDoneClassified = 0x17 carries the category byte, then the
status string.

The legacy FrameKind::Reply (0x10) and StreamDone (0x16) still decode,
as Ok, so a mixed-version pair of binaries does not fail on the wire.

Frame::reply_classified(kind, body) writes a classified reply.
Frame::reply_kind() reads back the category, or None if the frame is
not a reply. Frame::stream_done_classified and
Frame::decode_stream_done_classified do the same for streams.

## Where the category comes from
zapgui classifies at each reply site:
- handle_chain, handle_chain_run: as listed above.
- handle_overwrite: Whitelisted on success, Failed on failure, Error
  for a bad request shape.
- handle_retry and retry's arg errors: Error or ParseError per its
  own outcome.
- handle_last, handle_rg_run, handle_surface_review, error, focus,
  menu, copy-error: Ok or Error, depending on outcome.

A match on ReplyKind with no wildcard is what forces a new category
to be handled at every site. Do not add a wildcard match arm that
returns a default; give the new category a home.

## What zapcli does with it
LineStyle::from_reply_kind picks the terminal colour: Ok, Applied,
Partial and Whitelisted are Zap blue; Error, Failed and ParseError are
Error red; Denied, Cancelled and Timedout are Warning amber. The body
prints unchanged. The category never touches the clipboard.

## What NOT to put in the category
The category is a policy hint, not a summary. The body carries
everything a reader needs. Do not put a message in the category, and
do not make the body depend on the category for grammar.
