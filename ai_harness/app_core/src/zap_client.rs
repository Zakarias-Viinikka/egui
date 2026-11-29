//! Minimal client for zapgui's chain socket. Sends a chain block and
//! collects the final report. Framing is inlined (see zap_wire) so the
//! harness has no build-time coupling to zap's workspace.
//!
//! Frame layout on the wire: [kind: u8][length: u32 LE][bytes: UTF-8].

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const SOCKET: &str = "/run/user/1000/zap.sock";
const MAX_FRAME_BYTES: u32 = 16 * 1024 * 1024;

/// zapgui in the user's install location, relative to HOME. zapcli launches
/// the same binary when its own connect fails.
const GUI_REL_PATH: &str = ".local/bin/zapgui";
/// How long to wait for the socket after launching zapgui. zapcli waits this
/// long too.
const LAUNCH_WAIT: Duration = Duration::from_secs(3);
const LAUNCH_POLL: Duration = Duration::from_millis(50);

/// Working directory zapgui sees in the payload. The model writes
/// absolute paths, so this only decides where a stray relative path
/// would land.
const CWD_PREFIX: &str = "/tmp/ai_harness_scratch";

// FrameKind values we care about. See zap_wire::FrameKind.
const KIND_REQUEST: u8 = 0x01;
const KIND_CHAIN_RUN: u8 = 0x05;
const KIND_RG_RUN: u8 = 0x06;
const KIND_REPLY: u8 = 0x10;
const KIND_NOTICE: u8 = 0x11;
const KIND_STREAM_DATA: u8 = 0x13;
const KIND_STREAM_CLOSE: u8 = 0x15;
const KIND_STREAM_DONE: u8 = 0x16;
const KIND_STREAM_DONE_CLASSIFIED: u8 = 0x17;
// Reply<Kind> frame kinds, one per ReplyKind. See zap_wire.
const KIND_REPLY_OK: u8 = 0x20;
const KIND_REPLY_ERROR: u8 = 0x21;
const KIND_REPLY_APPLIED: u8 = 0x22;
const KIND_REPLY_PARTIAL: u8 = 0x23;
const KIND_REPLY_WHITELISTED: u8 = 0x24;
const KIND_REPLY_DENIED: u8 = 0x25;
const KIND_REPLY_FAILED: u8 = 0x26;
const KIND_REPLY_PARSE_ERROR: u8 = 0x27;
const KIND_REPLY_CANCELLED: u8 = 0x28;
const KIND_REPLY_TIMEDOUT: u8 = 0x29;

/// The classification zapgui sends alongside a chain result. Matches
/// crate::zap_wire::ReplyKind, kept here so the harness stays decoupled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainKind {
    Ok,
    Error,
    Applied,
    Partial,
    Whitelisted,
    Denied,
    Failed,
    ParseError,
    Cancelled,
    Timedout,
}

impl ChainKind {
    fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Ok),
            1 => Some(Self::Error),
            2 => Some(Self::Applied),
            3 => Some(Self::Partial),
            4 => Some(Self::Whitelisted),
            5 => Some(Self::Denied),
            6 => Some(Self::Failed),
            7 => Some(Self::ParseError),
            8 => Some(Self::Cancelled),
            9 => Some(Self::Timedout),
            _ => None,
        }
    }

    fn from_frame_kind(kind: u8) -> Option<Self> {
        match kind {
            KIND_REPLY_OK => Some(Self::Ok),
            KIND_REPLY_ERROR => Some(Self::Error),
            KIND_REPLY_APPLIED => Some(Self::Applied),
            KIND_REPLY_PARTIAL => Some(Self::Partial),
            KIND_REPLY_WHITELISTED => Some(Self::Whitelisted),
            KIND_REPLY_DENIED => Some(Self::Denied),
            KIND_REPLY_FAILED => Some(Self::Failed),
            KIND_REPLY_PARSE_ERROR => Some(Self::ParseError),
            KIND_REPLY_CANCELLED => Some(Self::Cancelled),
            KIND_REPLY_TIMEDOUT => Some(Self::Timedout),
            _ => None,
        }
    }
}

/// Reads the kind from a 0x17 frame's text. First char holds the kind,
/// either as a raw byte (0-9) or as an ASCII digit ('0'-'9'). Rest of
/// the text is the status string and is discarded here.
fn decode_classified(text: &str) -> ChainKind {
    let Some(first) = text.bytes().next() else {
        return ChainKind::Ok;
    };
    let b = if first.is_ascii_digit() {
        first - b'0'
    } else {
        first
    };
    ChainKind::from_byte(b).unwrap_or(ChainKind::Ok)
}

/// Send `block` as a chain request and block until zapgui closes the
/// stream. Returns the classification and whatever zapgui sent back.
pub fn run_chain(block: &str) -> Result<(ChainKind, String), String> {
    let payload = format!("{CWD_PREFIX}\n{block}");
    let mut stream = connect()?;
    write_frame(&mut stream, KIND_CHAIN_RUN, &payload)
        .map_err(|e| format!("write failed: {e}"))?;
    let mut out = String::new();
    let mut kind = ChainKind::Ok;
    loop {
        let (frame_kind, text) = match read_frame(&mut stream) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("read failed: {e}")),
        };
        match frame_kind {
            KIND_STREAM_DATA => out.push_str(&text),
            KIND_NOTICE => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&text);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            KIND_STREAM_DONE => break,
            KIND_STREAM_DONE_CLASSIFIED => {
                kind = decode_classified(&text);
                break;
            }
            KIND_STREAM_CLOSE => break,
            KIND_REPLY => {
                out.push_str(&text);
                break;
            }
            other => {
                if let Some(k) = ChainKind::from_frame_kind(other) {
                    kind = k;
                    out.push_str(&text);
                    break;
                }
            }
        }
    }
    Ok((kind, out))
}


/// Sends `text` as a plain Request frame. Some verbs (`retry`, `last`) have
/// handlers on zapgui's text side that its chain parser doesn't know about.
/// No cwd prefix — the caller passes the same text zapcli would, verbatim.
pub fn send_request(text: &str) -> Result<(ChainKind, String), String> {
    let mut stream = connect()?;
    write_frame(&mut stream, KIND_REQUEST, text)
        .map_err(|e| format!("write failed: {e}"))?;
    let mut out = String::new();
    let mut kind = ChainKind::Ok;
    loop {
        let (frame_kind, body) = match read_frame(&mut stream) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("read failed: {e}")),
        };
        match frame_kind {
            KIND_STREAM_DATA => out.push_str(&body),
            KIND_NOTICE => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&body);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            KIND_STREAM_DONE => break,
            KIND_STREAM_DONE_CLASSIFIED => {
                kind = decode_classified(&body);
                break;
            }
            KIND_STREAM_CLOSE => break,
            KIND_REPLY => {
                out.push_str(&body);
                break;
            }
            other => {
                if let Some(k) = ChainKind::from_frame_kind(other) {
                    kind = k;
                    out.push_str(&body);
                    break;
                }
            }
        }
    }
    Ok((kind, out))
}

/// Sends an rg request. Payload: `<cwd>\0<arg1>\0<arg2>...`. The cwd is
/// the folder zapgui checks every path against — paths outside are refused
/// by zapgui, not here.
pub fn send_rg_run(cwd: &str, args: &[String]) -> Result<(ChainKind, String), String> {
    let mut parts: Vec<String> = Vec::with_capacity(args.len() + 1);
    parts.push(cwd.to_string());
    parts.extend(args.iter().cloned());
    for p in &parts {
        if p.contains('\0') {
            return Err("rg: argument contains NUL".to_string());
        }
    }
    let text = parts.join("\0");
    let mut stream = connect()?;
    write_frame(&mut stream, KIND_RG_RUN, &text)
        .map_err(|e| format!("write failed: {e}"))?;
    let mut out = String::new();
    let mut kind = ChainKind::Ok;
    loop {
        let (frame_kind, body) = match read_frame(&mut stream) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("read failed: {e}")),
        };
        if let Some(k) = ChainKind::from_frame_kind(frame_kind) {
            kind = k;
            out.push_str(&body);
            break;
        }
        if frame_kind == KIND_REPLY {
            out.push_str(&body);
            break;
        }
        if frame_kind == KIND_STREAM_DATA {
            out.push_str(&body);
        }
    }
    Ok((kind, out))
}

fn write_frame(stream: &mut UnixStream, kind: u8, text: &str) -> io::Result<()> {
    let bytes = text.as_bytes();
    if bytes.len() as u64 > MAX_FRAME_BYTES as u64 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "frame too large"));
    }
    let mut header = [0u8; 5];
    header[0] = kind;
    header[1..5].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    stream.write_all(&header)?;
    stream.write_all(bytes)?;
    stream.flush()
}

fn read_frame(stream: &mut UnixStream) -> io::Result<(u8, String)> {
    let mut header = [0u8; 5];
    stream.read_exact(&mut header)?;
    let kind = header[0];
    let len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]);
    if len > MAX_FRAME_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut buf = vec![0u8; len as usize];
    stream.read_exact(&mut buf)?;
    let text = String::from_utf8(buf)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok((kind, text))
}

/// Connect to zapgui's socket, launching zapgui first if nothing is
/// listening. The socket only exists while zapgui runs, so a plain connect
/// fails on a machine where zapgui hasn't been started yet.
fn connect() -> Result<UnixStream, String> {
    let first_err = match UnixStream::connect(SOCKET) {
        Ok(stream) => return Ok(stream),
        Err(e) => e,
    };
    let home = match std::env::var_os("HOME") {
        Some(h) if !h.is_empty() => h,
        _ => {
            return Err(format!(
                "could not connect to {SOCKET}: {first_err} (HOME is unset, so zapgui can't be launched)"
            ))
        }
    };
    let gui = PathBuf::from(home).join(GUI_REL_PATH);
    let mut child = match Command::new(&gui).arg("--hidden").spawn() {
        Ok(c) => c,
        Err(e) => {
            return Err(format!(
                "could not connect to {SOCKET}: {first_err}; could not launch {}: {e}",
                gui.display()
            ))
        }
    };
    let deadline = Instant::now() + LAUNCH_WAIT;
    let mut last_err = first_err;
    while Instant::now() < deadline {
        match UnixStream::connect(SOCKET) {
            Ok(stream) => return Ok(stream),
            Err(e) => last_err = e,
        }
        match child.try_wait() {
            // A zapgui that exits may still have brought the socket up, so
            // try once more before calling it a failure.
            Ok(Some(status)) => {
                return match UnixStream::connect(SOCKET) {
                    Ok(stream) => Ok(stream),
                    Err(e) => Err(format!(
                        "could not connect to {SOCKET}: {e}; {} exited during launch ({status})",
                        gui.display()
                    )),
                }
            }
            Ok(None) => {}
            Err(e) => {
                return Err(format!(
                    "could not connect to {SOCKET}: {last_err}; could not check on {}: {e}",
                    gui.display()
                ))
            }
        }
        thread::sleep(LAUNCH_POLL);
    }
    Err(format!(
        "could not connect to {SOCKET}: {last_err}; launched {} but the socket never appeared",
        gui.display()
    ))
}
