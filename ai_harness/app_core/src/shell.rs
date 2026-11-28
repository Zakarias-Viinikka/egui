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
/// `done` flips once the process has exited and the exit-code line is in.
pub struct ShellRun {
    pub pgid: i32,
    pub output: Arc<Mutex<String>>,
    pub done: Arc<AtomicBool>,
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
        if let Ok(mut buf) = output_done.lock() {
            buf.push_str(&format!("exit {code}\n"));
        }
        done_flag.store(true, Ordering::SeqCst);
        (*repaint_done)();
    });

    Ok(ShellRun { pgid, output, done })
}

/// Sends SIGINT to the block's process group. Same effect as Ctrl+C in a
/// real terminal — the process asks to quit; it can still ignore the signal.
pub fn interrupt(run: &ShellRun) {
    // SAFETY: `run.pgid` is a live process group id we created. `killpg`
    // doesn't dereference any pointer we own.
    unsafe {
        libc::killpg(run.pgid, libc::SIGINT);
    }
}