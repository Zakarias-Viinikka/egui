//! Runs one shell block from the model. Every block is a fresh bash
//! process, with no working-directory state carried between blocks.
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The scratch folder shell blocks run in when they don't `cd`
/// themselves. Kept empty so a stray relative path lands somewhere safe.
const SCRATCH: &str = "/tmp/ai_harness_scratch";

/// A running shell block. `output` collects stdout+stderr as they arrive;
/// `done` flips once the process has exited and its output is complete.
/// A non-zero exit code is appended as a last line; a clean exit adds none.
pub struct ShellRun {
    pub pgid: i32,
    pub output: Arc<Mutex<String>>,
    pub done: Arc<AtomicBool>,
    /// Set by the first interrupt. A second press skips the polite signals
    /// and goes straight to SIGKILL.
    pub killed: Arc<AtomicBool>,
}

/// Starts a bash process for `block` in its own process group so the whole
/// tree can be interrupted with one signal. Output collects live.
pub fn spawn_block(
    block: &str,
    repaint: Arc<dyn Fn() + Send + Sync>,
) -> Result<ShellRun, String> {
    std::fs::create_dir_all(SCRATCH)
        .map_err(|e| format!("could not create {SCRATCH}: {e}"))?;
    let mut cmd = Command::new("bash");
    // No `-i`. Interactive bash loads the user's whole rc, and every block
    // hung once that was on: a block is not a terminal, and the rc can wait
    // for input that never comes. A block also runs under `process_group(0)`
    // so one killpg reaches the whole tree, which is only true while job
    // control is off.
    cmd.arg("-c")
        .arg(block)
        .current_dir(SCRATCH)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("could not start bash: {e}"))?;
    let pgid = child.id() as i32;
    let output = Arc::new(Mutex::new(String::new()));
    let done = Arc::new(AtomicBool::new(false));
    let killed = Arc::new(AtomicBool::new(false));

    let stdout = child.stdout.take().ok_or("no stdout pipe on bash")?;
    let stderr = child.stderr.take().ok_or("no stderr pipe on bash")?;
    let pipes: Vec<Box<dyn std::io::Read + Send>> = vec![Box::new(stdout), Box::new(stderr)];
    for pipe in pipes {
        let output = output.clone();
        let repaint = repaint.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(pipe);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if let Ok(mut buf) = output.lock() {
                    buf.push_str(&line);
                    buf.push('\n');
                }
                (*repaint)();
            }
        });
    }

    let output_done = output.clone();
    let done_flag = done.clone();
    let repaint_done = repaint.clone();
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        // A clean exit says nothing the output doesn't already say, and it
        // was the last line of every run. A non-zero code is worth keeping:
        // the model needs to know the block failed.
        if code != 0 {
            if let Ok(mut buf) = output_done.lock() {
                buf.push_str(&format!("exit {code}\n"));
            }
        }
        done_flag.store(true, Ordering::SeqCst);
        (*repaint_done)();
    });

    Ok(ShellRun {
        pgid,
        output,
        done,
        killed,
    })
}


/// Stops the block's process group. The first call is polite: SIGINT, the
/// same as Ctrl+C in a real terminal, then SIGTERM and SIGKILL on a short
/// timer. A second call kills at once — interactive bash ignores SIGTERM,
/// so the timer can come to nothing, and the user pressing cancel again
/// means "stop being polite". Calling it on a block that already exited
/// does nothing.
pub fn interrupt(run: &ShellRun) {
    if run.done.load(Ordering::SeqCst) {
        return;
    }
    let pgid = run.pgid;
    let done = run.done.clone();
    let already = run.killed.swap(true, Ordering::SeqCst);
    // SAFETY: `pgid` is a process group id we created in `spawn_block` with
    // `process_group(0)`, and the check above says it is still alive.
    // `killpg` doesn't dereference any pointer we own.
    unsafe {
        libc::killpg(
            pgid,
            if already { libc::SIGKILL } else { libc::SIGINT },
        );
    }
    if already {
        return;
    }
    std::thread::spawn(move || {
        for (wait_ms, signal) in [(400u64, libc::SIGTERM), (1000, libc::SIGKILL)] {
            std::thread::sleep(std::time::Duration::from_millis(wait_ms));
            if done.load(Ordering::SeqCst) {
                return;
            }
            // SAFETY: as above. The `done` check is what keeps a reused pgid
            // from being signalled after the block exited.
            unsafe {
                libc::killpg(pgid, signal);
            }
        }
    });
}