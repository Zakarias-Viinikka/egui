//! Wire types shared by zapcli and zapgui: framed messages over a Unix
//! socket, plus the cargo allow-list that the cargo verb will consult.
//!
//! Frame layout on the wire:
//!
//! ```text
//! [kind: u8][length: u32 little-endian][bytes: length UTF-8]
//! ```
//! One connection carries one request. A plain request is: zapcli sends a
//! Request frame, zapgui replies with one Reply frame, then the connection
//! closes. Stream frames are carried on the same connection and described
//! by the plan; only the frame type lives here.
pub mod cargo_gate;
pub mod chain;
pub mod config;
pub mod extensions;
pub mod fix_offer;
pub mod hidden;
pub mod linefold;
pub mod retry_id;
pub mod rg_args;
use std::io::{self, Read, Write};
/// Maximum size of a single frame's payload, in bytes. A user paste of a
/// chain should fit comfortably; anything bigger is refused with a clear
/// error rather than allocating an unbounded buffer.
pub const MAX_FRAME_BYTES: u32 = 16 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameKind {
    /// zapcli -> zapgui. Text is the request, same text as today.
    Request = 0x01,
    /// zapcli -> zapgui. Stop the current run. Text is empty.
    Cancel = 0x02,
    /// zapcli -> zapgui. Start a cargo run. Text is `<cwd>\0<arg1>\0...`.
    CargoRun = 0x03,
    /// zapcli -> zapgui. Run a file. Text is `<cwd>\0<arg1>\0...`.
    RunFile = 0x04,
    /// zapcli -> zapgui. A chain that ends in a run step. Text is
    /// `<cwd>\n<block>`. The connection stays open through review, the
    /// writes, and the run.
    ChainRun = 0x05,
    /// zapcli -> zapgui. Run ripgrep. Text is `<cwd>\0<arg1>\0...`.
    /// One shot reply, not a stream.
    RgRun = 0x06,
    /// zapgui -> zapcli. The single final answer for a plain request.
    /// Pre-classification. New senders use the Reply* variants below.
    Reply = 0x10,
    /// zapgui -> zapcli. One line for the main scrollback.
    Notice = 0x11,
    /// zapgui -> zapcli. Open the stream pane. Text is the title.
    StreamOpen = 0x12,
    /// zapgui -> zapcli. Append output. Text is the chunk.
    StreamData = 0x13,
    /// zapgui -> zapcli. Clear the pane's buffer.
    StreamClear = 0x14,
    /// zapgui -> zapcli. Hide the pane. Text is empty.
    StreamClose = 0x15,
    /// zapgui -> zapcli. The run finished. Text is the exit status.
    StreamDone = 0x16,
    /// zapgui -> zapcli. Same as StreamDone but the first char of the
    /// text is a ReplyKind byte. The rest is the status string.
    StreamDoneClassified = 0x17,
    /// zapgui -> zapcli. A classified reply. Text is the body.
    /// See ReplyKind.
    ReplyOk = 0x20,
    ReplyError = 0x21,
    ReplyApplied = 0x22,
    ReplyPartial = 0x23,
    ReplyWhitelisted = 0x24,
    ReplyDenied = 0x25,
    ReplyFailed = 0x26,
    ReplyParseError = 0x27,
    ReplyCancelled = 0x28,
    ReplyTimedout = 0x29,
}
impl FrameKind {
    pub fn from_byte(b: u8) -> Option<Self> {
        Some(match b {
            0x01 => Self::Request,
            0x02 => Self::Cancel,
            0x03 => Self::CargoRun,
            0x04 => Self::RunFile,
            0x05 => Self::ChainRun,
            0x06 => Self::RgRun,
            0x10 => Self::Reply,
            0x11 => Self::Notice,
            0x12 => Self::StreamOpen,
            0x13 => Self::StreamData,
            0x14 => Self::StreamClear,
            0x15 => Self::StreamClose,
            0x16 => Self::StreamDone,
            0x17 => Self::StreamDoneClassified,
            0x20 => Self::ReplyOk,
            0x21 => Self::ReplyError,
            0x22 => Self::ReplyApplied,
            0x23 => Self::ReplyPartial,
            0x24 => Self::ReplyWhitelisted,
            0x25 => Self::ReplyDenied,
            0x26 => Self::ReplyFailed,
            0x27 => Self::ReplyParseError,
            0x28 => Self::ReplyCancelled,
            0x29 => Self::ReplyTimedout,
            _ => return None,
        })
    }
}

/// The classification zapgui attaches to every reply and every finished
/// stream. A client can pick a policy off `kind` without parsing the
/// body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ReplyKind {
    /// Built-in success. "cat copied", "last showed X", "surface trusted".
    Ok = 0,
    /// Built-in failure. Bad path, hidetn, unknown shape.
    Error = 1,
    /// User confirmed, every step applied.
    Applied = 2,
    /// User confirmed, some steps marked, some applied.
    Partial = 3,
    /// Chain auto-applied without review.
    Whitelisted = 4,
    /// User denied the whole chain.
    Denied = 5,
    /// Chain attempted but nothing was written. Play failure, protected
    /// clash, writer failure, handler gone.
    Failed = 6,
    /// The chain body didn't parse.
    ParseError = 7,
    /// Cancel frame from the client stopped the wait loop.
    Cancelled = 8,
    /// The 600-second window expired before the user acted.
    Timedout = 9,
}

impl ReplyKind {
    pub fn from_byte(b: u8) -> Option<Self> {
        Some(match b {
            0 => Self::Ok,
            1 => Self::Error,
            2 => Self::Applied,
            3 => Self::Partial,
            4 => Self::Whitelisted,
            5 => Self::Denied,
            6 => Self::Failed,
            7 => Self::ParseError,
            8 => Self::Cancelled,
            9 => Self::Timedout,
            _ => return None,
        })
    }

    pub fn to_frame_kind(self) -> FrameKind {
        match self {
            Self::Ok => FrameKind::ReplyOk,
            Self::Error => FrameKind::ReplyError,
            Self::Applied => FrameKind::ReplyApplied,
            Self::Partial => FrameKind::ReplyPartial,
            Self::Whitelisted => FrameKind::ReplyWhitelisted,
            Self::Denied => FrameKind::ReplyDenied,
            Self::Failed => FrameKind::ReplyFailed,
            Self::ParseError => FrameKind::ReplyParseError,
            Self::Cancelled => FrameKind::ReplyCancelled,
            Self::Timedout => FrameKind::ReplyTimedout,
        }
    }

    pub fn from_frame_kind(kind: FrameKind) -> Option<Self> {
        Some(match kind {
            FrameKind::Reply | FrameKind::ReplyOk => Self::Ok,
            FrameKind::ReplyError => Self::Error,
            FrameKind::ReplyApplied => Self::Applied,
            FrameKind::ReplyPartial => Self::Partial,
            FrameKind::ReplyWhitelisted => Self::Whitelisted,
            FrameKind::ReplyDenied => Self::Denied,
            FrameKind::ReplyFailed => Self::Failed,
            FrameKind::ReplyParseError => Self::ParseError,
            FrameKind::ReplyCancelled => Self::Cancelled,
            FrameKind::ReplyTimedout => Self::Timedout,
            _ => return None,
        })
    }

    /// The word the stream pane shows next to the kind's colour.
    /// Present tense, lowercase, no trailing punctuation.
    pub fn status_word(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Error => "error",
            Self::Applied => "applied",
            Self::Partial => "partial",
            Self::Whitelisted => "whitelisted",
            Self::Denied => "denied",
            Self::Failed => "failed",
            Self::ParseError => "parse error",
            Self::Cancelled => "cancelled",
            Self::Timedout => "timed out",
        }
    }
}

/// A reply plus its classification. Built by zapgui; decoded by zapcli
/// (and, later, by any other client).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub kind: ReplyKind,
    pub body: String,
}

impl Reply {
    pub fn ok(body: impl Into<String>) -> Self {
        Self { kind: ReplyKind::Ok, body: body.into() }
    }
    pub fn error(body: impl Into<String>) -> Self {
        Self { kind: ReplyKind::Error, body: body.into() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub kind: FrameKind,
    pub text: String,
}
impl Frame {
    pub fn request(text: impl Into<String>) -> Self {
        Self { kind: FrameKind::Request, text: text.into() }
    }
    pub fn cancel() -> Self {
        Self { kind: FrameKind::Cancel, text: String::new() }
    }
    /// Encode a cargo run request. `cwd` first, then each argument.
    /// Arguments must not contain NUL; the parser refuses if any do.
    pub fn cargo_run(cwd: &str, args: &[String]) -> Result<Self, String> {
        let mut parts = vec![cwd.to_string()];
        parts.extend(args.iter().cloned());
        for p in &parts {
            if p.contains('\0') {
                return Err("cargo: argument contains NUL".to_string());
            }
        }
        Ok(Self { kind: FrameKind::CargoRun, text: parts.join("\0") })
    }
    /// Decode a cargo run request into (cwd, args).
    pub fn decode_cargo_run(text: &str) -> Option<(String, Vec<String>)> {
        decode_cwd_and_args(text)
    }
    /// Encode a chain-run request. Text is `<cwd>\n<block>`, the same
    /// payload shape as `request`.
    pub fn chain_run(payload: impl Into<String>) -> Self {
        Self { kind: FrameKind::ChainRun, text: payload.into() }
    }
    /// Encode a ripgrep request. `cwd` first, then args.
    pub fn rg_run(cwd: &str, args: &[String]) -> Result<Self, String> {
        let mut parts = vec![cwd.to_string()];
        parts.extend(args.iter().cloned());
        for p in &parts {
            if p.contains('\0') {
                return Err("rg: argument contains NUL".to_string());
            }
        }
        Ok(Self { kind: FrameKind::RgRun, text: parts.join("\0") })
    }
    /// Decode a ripgrep request into (cwd, args).
    pub fn decode_rg_run(text: &str) -> Option<(String, Vec<String>)> {
        decode_cwd_and_args(text)
    }
    pub fn run_file(cwd: &str, args: &[String]) -> Result<Self, String> {
        let mut parts = vec![cwd.to_string()];
        parts.extend(args.iter().cloned());
        for p in &parts {
            if p.contains('\0') {
                return Err("run: argument contains NUL".to_string());
            }
        }
        Ok(Self { kind: FrameKind::RunFile, text: parts.join("\0") })
    }
    /// Decode a run-file request into (cwd, args).
    pub fn decode_run_file(text: &str) -> Option<(String, Vec<String>)> {
        decode_cwd_and_args(text)
    }
    pub fn reply(text: impl Into<String>) -> Self {
        Self { kind: FrameKind::Reply, text: text.into() }
    }
    /// A classified reply. The kind travels as its own FrameKind byte;
    /// the body is the text payload.
    pub fn reply_classified(kind: ReplyKind, body: impl Into<String>) -> Self {
        Self { kind: kind.to_frame_kind(), text: body.into() }
    }
    /// Decode this frame's classification, if it is a reply frame. The
    /// legacy unclassified Reply decodes as ReplyKind::Ok.
    pub fn reply_kind(&self) -> Option<ReplyKind> {
        ReplyKind::from_frame_kind(self.kind)
    }
    /// A classified StreamDone. Text = [kind byte][status string].
    pub fn stream_done_classified(kind: ReplyKind, status: impl Into<String>) -> Self {
        let mut text = String::new();
        text.push((kind as u8) as char);
        text.push_str(status.into().as_str());
        Self { kind: FrameKind::StreamDoneClassified, text }
    }
    pub fn decode_stream_done_classified(&self) -> (ReplyKind, &str) {
        let mut chars = self.text.chars();
        let kind = chars
            .next()
            .and_then(|c| ReplyKind::from_byte(c as u8))
            .unwrap_or(ReplyKind::Ok);
        (kind, chars.as_str())
    }
    pub fn notice(text: impl Into<String>) -> Self {
        Self { kind: FrameKind::Notice, text: text.into() }
    }
    pub fn stream_open(title: impl Into<String>) -> Self {
        Self { kind: FrameKind::StreamOpen, text: title.into() }
    }
    pub fn stream_data(text: impl Into<String>) -> Self {
        Self { kind: FrameKind::StreamData, text: text.into() }
    }
    pub fn stream_clear() -> Self {
        Self { kind: FrameKind::StreamClear, text: String::new() }
    }
    pub fn stream_close() -> Self {
        Self { kind: FrameKind::StreamClose, text: String::new() }
    }
    pub fn stream_done(status: impl Into<String>) -> Self {
        Self { kind: FrameKind::StreamDone, text: status.into() }
    }
}
fn decode_cwd_and_args(text: &str) -> Option<(String, Vec<String>)> {
    let mut parts = text.split('\0').map(|s| s.to_string());
    let cwd = parts.next()?;
    let args: Vec<String> = parts.collect();
    Some((cwd, args))
}
pub fn write_frame<W: Write>(w: &mut W, frame: &Frame) -> io::Result<()> {
    let bytes = frame.text.as_bytes();
    if bytes.len() as u64 > MAX_FRAME_BYTES as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("frame payload {} bytes exceeds max {}", bytes.len(), MAX_FRAME_BYTES),
        ));
    }
    let mut header = [0u8; 5];
    header[0] = frame.kind as u8;
    header[1..5].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    w.write_all(&header)?;
    w.write_all(bytes)?;
    w.flush()?;
    Ok(())
}
pub fn read_frame<R: Read>(r: &mut R) -> io::Result<Frame> {
    let mut header = [0u8; 5];
    r.read_exact(&mut header)?;
    let kind = FrameKind::from_byte(header[0]).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unknown frame kind 0x{:02x}", header[0]),
        )
    })?;
    let len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]);
    if len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame length {len} exceeds max {MAX_FRAME_BYTES}"),
        ));
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf)?;
    let text = String::from_utf8(buf).map_err(|e| {
        io::Error::new(io::ErrorKind::InvalidData, format!("invalid utf-8: {e}"))
    })?;
    Ok(Frame { kind, text })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trips_every_kind() {
        let frames = [
            Frame::request("hello"),
            Frame::cancel(),
            Frame::chain_run("payload"),
            Frame::rg_run("cwd", &["pat".to_string()]).expect("rg"),
            Frame::reply("world"),
            Frame::reply_classified(ReplyKind::Ok, "body"),
            Frame::reply_classified(ReplyKind::Error, "body"),
            Frame::reply_classified(ReplyKind::Applied, "body"),
            Frame::reply_classified(ReplyKind::Partial, "body"),
            Frame::reply_classified(ReplyKind::Whitelisted, "body"),
            Frame::reply_classified(ReplyKind::Denied, "body"),
            Frame::reply_classified(ReplyKind::Failed, "body"),
            Frame::reply_classified(ReplyKind::ParseError, "body"),
            Frame::reply_classified(ReplyKind::Cancelled, "body"),
            Frame::reply_classified(ReplyKind::Timedout, "body"),
            Frame::stream_done_classified(ReplyKind::Applied, "done"),
            Frame::notice("one line"),
            Frame::stream_open("cargo run"),
            Frame::stream_data("Compiling ...\n"),
            Frame::stream_clear(),
            Frame::stream_close(),
            Frame::stream_done("exit 1"),
        ];
        let mut buf: Vec<u8> = Vec::new();
        for f in &frames {
            write_frame(&mut buf, f).expect("write");
        }
        let mut cursor = std::io::Cursor::new(buf);
        for expected in &frames {
            let got = read_frame(&mut cursor).expect("read");
            assert_eq!(&got, expected);
        }
    }
    #[test]
    fn rejects_unknown_kind() {
        let bytes = [0xFFu8, 0, 0, 0, 0];
        let mut cursor = std::io::Cursor::new(bytes);
        let err = read_frame(&mut cursor).expect_err("should fail");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }
    #[test]
    fn rejects_huge_length() {
        // kind = Reply, length = u32::MAX
        let bytes = [0x10u8, 0xFF, 0xFF, 0xFF, 0xFF];
        let mut cursor = std::io::Cursor::new(bytes);
        let err = read_frame(&mut cursor).expect_err("should fail");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }
    #[test]
    fn empty_payload_is_ok() {
        let mut buf: Vec<u8> = Vec::new();
        write_frame(&mut buf, &Frame::reply("")).expect("write");
        let mut cursor = std::io::Cursor::new(buf);
        let got = read_frame(&mut cursor).expect("read");
        assert_eq!(got.kind, FrameKind::Reply);
        assert_eq!(got.text, "");
    }
    #[test]
    fn every_reply_kind_has_a_distinct_frame_kind() {
        use std::collections::HashSet;
        let kinds = [
            ReplyKind::Ok,
            ReplyKind::Error,
            ReplyKind::Applied,
            ReplyKind::Partial,
            ReplyKind::Whitelisted,
            ReplyKind::Denied,
            ReplyKind::Failed,
            ReplyKind::ParseError,
            ReplyKind::Cancelled,
            ReplyKind::Timedout,
        ];
        let mut seen: HashSet<u8> = HashSet::new();
        for k in kinds {
            let fk = k.to_frame_kind();
            assert!(seen.insert(fk as u8), "duplicate FrameKind for {k:?}");
            assert_eq!(ReplyKind::from_frame_kind(fk), Some(k));
            assert_eq!(FrameKind::from_byte(fk as u8), Some(fk));
        }
    }
    #[test]
    fn legacy_reply_frame_is_ok() {
        let f = Frame::reply("body");
        assert_eq!(f.reply_kind(), Some(ReplyKind::Ok));
    }
    #[test]
    fn classified_reply_carries_kind_and_body() {
        for kind in [
            ReplyKind::Ok,
            ReplyKind::Error,
            ReplyKind::Applied,
            ReplyKind::Partial,
            ReplyKind::Whitelisted,
            ReplyKind::Denied,
            ReplyKind::Failed,
            ReplyKind::ParseError,
            ReplyKind::Cancelled,
            ReplyKind::Timedout,
        ] {
            let f = Frame::reply_classified(kind, "the body");
            assert_eq!(f.reply_kind(), Some(kind));
            assert_eq!(f.text, "the body");
        }
    }
    #[test]
    fn stream_done_classified_preserves_kind_and_status() {
        for kind in [
            ReplyKind::Ok,
            ReplyKind::Applied,
            ReplyKind::Failed,
            ReplyKind::Cancelled,
            ReplyKind::Timedout,
        ] {
            let f = Frame::stream_done_classified(kind, "exit 0");
            let (k, status) = f.decode_stream_done_classified();
            assert_eq!(k, kind);
            assert_eq!(status, "exit 0");
        }
    }
}
pub mod argv {
    //! Split a cargo command line into arguments. Single quotes, double
    //! quotes and backslash are honoured; nothing else is special, so $,
    //! backticks, pipes and globs are plain text. Never calls a shell.
    pub fn split(line: &str) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        let mut current = String::new();
        let mut chars = line.chars().peekable();
        let mut in_single = false;
        let mut in_double = false;
        let mut has_current = false;
        while let Some(c) = chars.next() {
            if in_single {
                if c == '\'' {
                    in_single = false;
                } else {
                    current.push(c);
                }
                continue;
            }
            if in_double {
                if c == '"' {
                    in_double = false;
                } else if c == '\\' {
                    if let Some(&next) = chars.peek() {
                        chars.next();
                        current.push(next);
                    }
                } else {
                    current.push(c);
                }
                continue;
            }
            match c {
                '\'' => { in_single = true; has_current = true; }
                '"' => { in_double = true; has_current = true; }
                '\\' => {
                    if let Some(&next) = chars.peek() {
                        chars.next();
                        current.push(next);
                        has_current = true;
                    }
                }
                c if c.is_whitespace() => {
                    if has_current {
                        out.push(std::mem::take(&mut current));
                        has_current = false;
                    }
                }
                c => { current.push(c); has_current = true; }
            }
        }
        if in_single {
            return Err("unterminated single quote".to_string());
        }
        if in_double {
            return Err("unterminated double quote".to_string());
        }
        if has_current {
            out.push(current);
        }
        Ok(out)
    }
    #[cfg(test)]
    mod tests {
        use super::split;
        #[test]
        fn plain_words() {
            assert_eq!(split("build --release").unwrap(), vec!["build", "--release"]);
        }
        #[test]
        fn double_quotes_keep_spaces() {
            assert_eq!(split("run \"a b\"").unwrap(), vec!["run", "a b"]);
        }
        #[test]
        fn single_quotes_keep_dollar_literal() {
            assert_eq!(split("run '$HOME'").unwrap(), vec!["run", "$HOME"]);
        }
        #[test]
        fn backslash_escapes_space() {
            assert_eq!(split("run a\\ b").unwrap(), vec!["run", "a b"]);
        }
        #[test]
        fn unterminated_quotes_error() {
            assert!(split("run 'x").is_err());
            assert!(split("run \"x").is_err());
        }
        #[test]
        fn empty_gives_empty() {
            assert_eq!(split("").unwrap(), Vec::<String>::new());
            assert_eq!(split("   ").unwrap(), Vec::<String>::new());
        }
    }
}
pub mod repair;