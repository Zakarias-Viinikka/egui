//! The flag whitelist. Single source of truth for the parser, the
//! supported-list errors, and the short-form echo.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TakeValue {
    None,
    Text,
    Number,
    Word,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlagKind {
    Boolean,
    OutputFilesWithMatches,
    OutputCount,
    Ignored,
    RejectRecursive,
}

pub(crate) struct FlagRow {
    pub(crate) short: Option<char>,
    pub(crate) long: &'static str,
    pub(crate) takes_value: TakeValue,
    pub(crate) kind: FlagKind,
}

pub(crate) const ROWS: &[FlagRow] = &[
    FlagRow { short: Some('i'), long: "ignore-case", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: Some('s'), long: "case-sensitive", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: Some('S'), long: "smart-case", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: Some('w'), long: "word-regexp", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: Some('x'), long: "line-regexp", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: Some('F'), long: "fixed-strings", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: Some('v'), long: "invert-match", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: Some('U'), long: "multiline", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: None, long: "hidden", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: None, long: "no-ignore", takes_value: TakeValue::None, kind: FlagKind::Boolean },
    FlagRow { short: Some('l'), long: "files-with-matches", takes_value: TakeValue::None, kind: FlagKind::OutputFilesWithMatches },
    FlagRow { short: Some('c'), long: "count", takes_value: TakeValue::None, kind: FlagKind::OutputCount },
    FlagRow { short: Some('e'), long: "regexp", takes_value: TakeValue::Text, kind: FlagKind::Ignored },
    FlagRow { short: Some('A'), long: "after-context", takes_value: TakeValue::Number, kind: FlagKind::Ignored },
    FlagRow { short: Some('B'), long: "before-context", takes_value: TakeValue::Number, kind: FlagKind::Ignored },
    FlagRow { short: Some('C'), long: "context", takes_value: TakeValue::Number, kind: FlagKind::Ignored },
    FlagRow { short: Some('m'), long: "max-count", takes_value: TakeValue::Number, kind: FlagKind::Ignored },
    FlagRow { short: Some('t'), long: "type", takes_value: TakeValue::Word, kind: FlagKind::Ignored },
    FlagRow { short: Some('T'), long: "type-not", takes_value: TakeValue::Word, kind: FlagKind::Ignored },
    FlagRow { short: Some('g'), long: "glob", takes_value: TakeValue::Word, kind: FlagKind::Ignored },
    FlagRow { short: Some('n'), long: "line-number", takes_value: TakeValue::None, kind: FlagKind::Ignored },
    FlagRow { short: Some('H'), long: "with-filename", takes_value: TakeValue::None, kind: FlagKind::Ignored },
    FlagRow { short: None, long: "no-heading", takes_value: TakeValue::None, kind: FlagKind::Ignored },
    FlagRow { short: Some('r'), long: "recursive", takes_value: TakeValue::None, kind: FlagKind::RejectRecursive },
    FlagRow { short: Some('R'), long: "recursive", takes_value: TakeValue::None, kind: FlagKind::RejectRecursive },
];

pub(crate) fn find_long_row(name: &str) -> Option<&'static FlagRow> {
    ROWS.iter().find(|r| r.long == name)
}

pub(crate) fn supported_list() -> String {
    let mut parts: Vec<String> = Vec::new();
    for row in ROWS {
        if matches!(row.kind, FlagKind::RejectRecursive) && row.short == Some('R') {
            continue;
        }
        let s = match row.short {
            Some(c) => format!("-{}/--{}", c, row.long),
            None => format!("--{}", row.long),
        };
        parts.push(s);
    }
    parts.join(", ")
}

pub(crate) fn recursive_err() -> String {
    "rg: -r/-R/--recursive is not supported. rg is already recursive and search-only here; use replace/overwrite chains to edit".to_string()
}

pub(crate) fn extended_err() -> String {
    "rg: -E is not supported. rg regexes are already extended; drop -E".to_string()
}

pub(crate) fn mutual_exclusive() -> String {
    "rg: -l and -c can't be used together".to_string()
}
