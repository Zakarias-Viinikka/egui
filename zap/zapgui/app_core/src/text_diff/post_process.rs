use super::rows::{DiffRow, RowKind, Side};

pub struct DiffRowProcessedForUi {
    pub rows: Vec<DiffRow>,
    pub kind: RowKind,
}

fn run_kind(rows: &[DiffRow]) -> RowKind {
    let mut kind: Option<RowKind> = None;
    for r in rows.iter().filter(|r| r.kind != RowKind::Equal) {
        kind = match kind {
            None => Some(r.kind.clone()),
            Some(k) if k == r.kind => Some(k),
            Some(_) => Some(RowKind::Change),
        };
    }
    kind.unwrap_or(RowKind::Equal)
}

fn side_is_blank(side: &Option<Side>) -> bool {
    side.as_ref()
        .map(|s| s.text.trim().is_empty())
        .unwrap_or(true)
}

fn neutralize(r: &DiffRow) -> DiffRow {
    let mut row = r.clone();
    if row.kind != RowKind::Equal && side_is_blank(&row.left) && side_is_blank(&row.right) {
        row.kind = RowKind::Equal;
    }
    row
}

fn flush_equals(out: &mut Vec<DiffRowProcessedForUi>, equals: &mut Vec<DiffRow>) {
    if !equals.is_empty() {
        out.push(DiffRowProcessedForUi {
            rows: std::mem::take(equals),
            kind: RowKind::Equal,
        });
    }
}

/// Pair consecutive Delete-then-Insert runs into single Change rows,
/// positionally. Extra deletes on either side keep their own row.
/// Visual only: paired rows are Change with `edit: false` and no
/// byte-level marks, so they draw red-left/green-right without
/// pretending the two lines are similar. Matches the
/// CollapsedDeleteAndInsert relationship from web_diff_viewer. Runs on
/// the display side (after moves have been detected from the raw
/// pair_lines output) so move detection still sees the original runs.
fn collapse_delete_insert(run: Vec<DiffRow>) -> Vec<DiffRow> {
    let mut out: Vec<DiffRow> = Vec::with_capacity(run.len());
    let mut i = 0;
    while i < run.len() {
        if !matches!(run[i].kind, RowKind::Delete) {
            out.push(run[i].clone());
            i += 1;
            continue;
        }
        let del_start = i;
        while i < run.len() && run[i].kind == RowKind::Delete {
            i += 1;
        }
        let del_count = i - del_start;
        let ins_start = i;
        while i < run.len() && run[i].kind == RowKind::Insert {
            i += 1;
        }
        let ins_count = i - ins_start;
        let paired = del_count.min(ins_count);
        for k in 0..paired {
            let l = run[del_start + k].left.clone();
            let r = run[ins_start + k].right.clone();
            out.push(DiffRow::new(l, r, RowKind::Change));
        }
        for k in paired..del_count {
            out.push(run[del_start + k].clone());
        }
        for k in paired..ins_count {
            out.push(run[ins_start + k].clone());
        }
    }
    out
}
pub fn process(rows: &[DiffRow]) -> Vec<DiffRowProcessedForUi> {
    let mut out: Vec<DiffRowProcessedForUi> = Vec::new();
    let mut equals: Vec<DiffRow> = Vec::new();
    let mut i = 0;

    while i < rows.len() {
        if rows[i].kind == RowKind::Equal {
            equals.push(rows[i].clone());
            i += 1;
            continue;
        }

        let start = i;
        while i < rows.len() && rows[i].kind != RowKind::Equal {
            i += 1;
        }

        let raw: Vec<DiffRow> = rows[start..i].to_vec();
        let run: Vec<DiffRow> = collapse_delete_insert(raw).iter().map(neutralize).collect();
        if run.iter().all(|r| r.kind == RowKind::Equal) {
            equals.extend(run);
            continue;
        }

        flush_equals(&mut out, &mut equals);

        let kind = run_kind(&run);
        out.push(DiffRowProcessedForUi { rows: run, kind });
    }

    flush_equals(&mut out, &mut equals);
    out
}

pub fn debug_format(blocks: &[DiffRowProcessedForUi]) -> String {
    let mut out = String::new();
    for (i, block) in blocks.iter().enumerate() {
        out.push_str(&format!("[{}] {:?}\n", i, block.kind));
        for row in &block.rows {
            let l = match &row.left {
                Some(s) => format!(
                    "  L {:>4} | {}",
                    s.lineno.map(|n| n.to_string()).unwrap_or_else(|| "?".into()),
                    s.text
                ),
                None => "  L    . |".to_string(),
            };
            let r = match &row.right {
                Some(s) => format!(
                    "  R {:>4} | {}",
                    s.lineno.map(|n| n.to_string()).unwrap_or_else(|| "?".into()),
                    s.text
                ),
                None => "  R    . |".to_string(),
            };
            out.push_str(&l);
            out.push('\n');
            out.push_str(&r);
            out.push('\n');
        }
        out.push('\n');
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: RowKind, left: &str, right: &str) -> DiffRow {
        DiffRow::new(
            Some(Side::new(None, left.to_string())),
            Some(Side::new(None, right.to_string())),
            kind,
        )
    }

    #[test]
    fn process_collapses_delete_insert_into_change_pairs() {
        let rows = vec![
            DiffRow::new(Some(Side::new(Some(1), "old alpha".into())), None, RowKind::Delete),
            DiffRow::new(Some(Side::new(Some(2), "old beta".into())), None, RowKind::Delete),
            DiffRow::new(None, Some(Side::new(Some(1), "new gamma".into())), RowKind::Insert),
            DiffRow::new(None, Some(Side::new(Some(2), "new delta".into())), RowKind::Insert),
        ];
        let blocks = process(&rows);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].rows.len(), 2);
        for row in &blocks[0].rows {
            assert_eq!(row.kind, RowKind::Change);
            assert!(!row.edit, "collapsed pairs are not real edits");
            assert!(row.left.as_ref().map(|s| s.changed.is_empty()).unwrap_or(true));
            assert!(row.right.as_ref().map(|s| s.changed.is_empty()).unwrap_or(true));
        }
        assert_eq!(blocks[0].rows[0].left.as_ref().unwrap().text, "old alpha");
        assert_eq!(blocks[0].rows[0].right.as_ref().unwrap().text, "new gamma");
        assert_eq!(blocks[0].rows[1].left.as_ref().unwrap().text, "old beta");
        assert_eq!(blocks[0].rows[1].right.as_ref().unwrap().text, "new delta");
    }
    #[test]
    fn process_collapses_min_and_leaves_extra_deletes_alone() {
        let rows = vec![
            DiffRow::new(Some(Side::new(Some(1), "old a".into())), None, RowKind::Delete),
            DiffRow::new(Some(Side::new(Some(2), "old b".into())), None, RowKind::Delete),
            DiffRow::new(Some(Side::new(Some(3), "old c".into())), None, RowKind::Delete),
            DiffRow::new(None, Some(Side::new(Some(1), "new a".into())), RowKind::Insert),
        ];
        let blocks = process(&rows);
        let flat: Vec<RowKind> = blocks
            .iter()
            .flat_map(|b| b.rows.iter().map(|r| r.kind.clone()))
            .collect();
        assert_eq!(flat, vec![RowKind::Change, RowKind::Delete, RowKind::Delete]);
    }
    #[test]
    fn process_does_not_collapse_insert_before_delete() {
        let rows = vec![
            DiffRow::new(None, Some(Side::new(Some(1), "inserted".into())), RowKind::Insert),
            DiffRow::new(Some(Side::new(Some(1), "deleted".into())), None, RowKind::Delete),
        ];
        let blocks = process(&rows);
        let flat: Vec<RowKind> = blocks
            .iter()
            .flat_map(|b| b.rows.iter().map(|r| r.kind.clone()))
            .collect();
        assert_eq!(flat, vec![RowKind::Insert, RowKind::Delete]);
    }
    #[test]
    fn equal_context_stays_in_separate_blocks() {
        let rows = vec![
            row(RowKind::Equal, "before 1", "before 1"),
            row(RowKind::Equal, "before 2", "before 2"),
            row(RowKind::Equal, "before 3", "before 3"),
            row(RowKind::Change, "old", "new"),
            row(RowKind::Equal, "after 1", "after 1"),
            row(RowKind::Equal, "after 2", "after 2"),
            row(RowKind::Equal, "after 3", "after 3"),
        ];

        let blocks = process(&rows);
        assert_eq!(
            blocks.iter().map(|b| b.rows.len()).collect::<Vec<_>>(),
            vec![3, 1, 3]
        );
        assert_eq!(
            blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>(),
            vec![RowKind::Equal, RowKind::Change, RowKind::Equal]
        );
    }
}
