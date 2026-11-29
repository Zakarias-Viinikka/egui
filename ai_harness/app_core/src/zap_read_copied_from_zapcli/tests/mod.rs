//! Tests for the copied read verbs: one file per verb, plus the block
//! runner here. Everything reaches its verb through `super::super::<verb>`,
//! so the verb modules stay private.

mod cat;
mod head;
mod ls;
mod path;
mod t;
mod tail;
mod testutil;
mod wc;

use super::{run_block, tokenize};

#[test]
fn tokenize_keeps_a_quoted_space() {
    assert_eq!(tokenize("cat \"/a b.txt\""), vec!["cat", "/a b.txt"]);
}

#[test]
fn run_block_rejects_a_line_that_is_not_a_read() {
    let err = run_block("create /tmp/x").unwrap_err();
    assert!(err.contains("not a read verb"), "got: {err}");
}
