use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread;
use zap_wire::{read_frame, write_frame, Frame, FrameKind, ReplyKind};

pub fn spawn(socket_path: &'static str) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let _ = std::fs::remove_file(socket_path);
        let listener = match UnixListener::bind(Path::new(socket_path)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("terminal_router: bind failed: {}", e);
                return;
            }
        };
        for stream in listener.incoming() {
            let stream = match stream {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("terminal_router: accept failed: {}", e);
                    continue;
                }
            };
            thread::spawn(move || handle_one(stream));
        }
    })
}

fn handle_one(mut stream: UnixStream) {
    crate::log::note("listener", "connection accepted");
    if !peer_is_zapcli(&stream) {
        crate::clipboard::suppress_for_thread();
        crate::log::note("listener", "peer is not zapcli; clipboard copies are off");
    }
    let frame = match read_frame(&mut stream) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return,
        Err(e) => {
            let _ = write_frame(
                &mut stream,
                &Frame::reply_classified(ReplyKind::Error, format!(
                    "zapgui: bad frame ({e}); is zapcli up to date?"
                )),
            );
            return;
        }
    };

    if frame.kind == FrameKind::CargoRun {
        crate::terminal_router::route_requests::handle_cargo_run(&mut stream, &frame.text);
        return;
    }
    if frame.kind == FrameKind::RunFile {
        crate::terminal_router::route_requests::handle_run_file(&mut stream, &frame.text);
        return;
    }
    crate::log::note("listener", &format!("frame kind={:?}", frame.kind));
    if frame.kind == FrameKind::ChainRun {
        crate::terminal_router::route_requests::handle_chain(&mut stream, &frame.text);
        return;
    }
    if frame.kind == FrameKind::RgRun {
        crate::terminal_router::route_requests::handle_rg_run(&mut stream, &frame.text);
        return;
    }

    if frame.kind != FrameKind::Request {
        let _ = write_frame(
            &mut stream,
            &Frame::reply_classified(ReplyKind::Error, format!(
                "zapgui: expected a request frame, got {:?}",
                frame.kind
            )),
        );
        return;
    }

    let request = frame.text.trim_end().to_string();
    if crate::terminal_router::route_requests::try_stream(&request, &mut stream) {
        return;
    }
    // A retry opens a review window, so its socket has to stay open until
    // the reviewer decides. Sending it through route() would queue the chain
    // and answer "queued" at once, leaving it with no waiter: approving it
    // would do nothing and the sender would get an empty reply.
    if request == "retry" || request.starts_with("retry ") {
        crate::log::note("listener", &format!("retry request: {request:?}"));
        crate::terminal_router::route_requests::handle_retry_stream(&mut stream, &request);
        crate::log::note("listener", "retry handler returned");
        return;
    }
    let (kind, reply) = crate::terminal_router::route_requests::route(&request);
    let _ = write_frame(&mut stream, &Frame::reply_classified(kind, reply));
}

/// True when the process on the other end of the socket is zapcli.
/// SO_PEERCRED gives the pid; /proc/<pid>/exe names the binary. Any
/// failure or unknown name counts as "not zapcli", which turns the
/// clipboard off for that connection.
fn peer_is_zapcli(stream: &UnixStream) -> bool {
    use std::os::unix::io::AsRawFd;
    let mut cred: libc::ucred = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut _ as *mut libc::c_void,
            &mut len,
        )
    };
    if rc != 0 {
        return false;
    }
    match std::fs::read_link(format!("/proc/{}/exe", cred.pid)) {
        Ok(exe) => exe.file_name().map(|n| n == "zapcli").unwrap_or(false),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_non_zapcli_peer_is_not_zapcli() {
        let (a, _b) = UnixStream::pair().expect("socketpair");
        assert!(!peer_is_zapcli(&a));
    }
}
