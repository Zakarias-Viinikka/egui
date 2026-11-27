//! Minimal client for zapgui's chain socket. Sends a chain block and
//! collects the final report. Framing is inlined (see zap_wire) so the
//! harness has no build-time coupling to zap's workspace.
//!
//! Frame layout on the wire: [kind: u8][length: u32 LE][bytes: UTF-8].

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;

const SOCKET: &str = "/run/user/1000/zap.sock";
const MAX_FRAME_BYTES: u32 = 16 * 1024 * 1024;

/// Working directory zapgui sees in the payload. The model writes
/// absolute paths, so this only decides where a stray relative path
/// would land.
const CWD_PREFIX: &str = "/tmp/ai_harness_scratch";

// FrameKind values we care about. See zap_wire::FrameKind.
const KIND_CHAIN_RUN: u8 = 0x05;
const KIND_REPLY: u8 = 0x10;
const KIND_NOTICE: u8 = 0x11;
const KIND_STREAM_DATA: u8 = 0x13;
const KIND_STREAM_CLOSE: u8 = 0x15;
const KIND_STREAM_DONE: u8 = 0x16;

/// Send `block` as a chain request and block until zapgui closes the
/// stream. Returns whatever it sent back (the model's target: for an
/// edit-only chain this is the short "applied N step(s)" report; for a
/// chain with a run step it's the run's output).
pub fn run_chain(block: &str) -> Result<String, String> {
    let payload = format!("{CWD_PREFIX}\n{block}");
    let mut stream = UnixStream::connect(SOCKET)
        .map_err(|e| format!("could not connect to {SOCKET}: {e}"))?;
    write_frame(&mut stream, KIND_CHAIN_RUN, &payload)
        .map_err(|e| format!("write failed: {e}"))?;
    let mut out = String::new();
    loop {
        let (kind, text) = match read_frame(&mut stream) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("read failed: {e}")),
        };
        match kind {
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
            KIND_STREAM_DONE | KIND_STREAM_CLOSE => break,
            KIND_REPLY => {
                out.push_str(&text);
                break;
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Whether a report from zapgui is a failed chain. Only the documented
/// failure shape is matched: "zap: nothing was written. step N of M ...".
pub fn is_error_report(report: &str) -> bool {
    report.trim_start().starts_with("zap: nothing was written")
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
