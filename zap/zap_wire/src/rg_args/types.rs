//! The public shapes rg_args hands to its callers.

/// How rg's output should be read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Lines,
    FilesWithMatches,
    Count,
}

/// One flag from the whitelist table, ready to pass to rg.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgFlag {
    pub long: &'static str,
    pub value: Option<String>,
}

impl RgFlag {
    pub fn arg(&self) -> String {
        match &self.value {
            Some(v) => format!("--{}={}", self.long, v),
            None => format!("--{}", self.long),
        }
    }
}

/// A fully resolved rg invocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgPlan {
    pub flags: Vec<RgFlag>,
    pub patterns: Vec<String>,
    /// cwd-relative. Empty means search cwd with no path argument.
    pub paths: Vec<String>,
    pub mode: Mode,
    pub notes: Vec<String>,
    pub echo: String,
}
