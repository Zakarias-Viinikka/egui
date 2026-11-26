//! Runs one shell block from the model. Every block is a fresh bash
//! process, with no working-directory state carried between blocks.

use std::process::Command;

/// The scratch folder shell blocks run in when they don't `cd`
/// themselves. Kept empty so a stray relative path lands somewhere safe.
const SCRATCH: &str = "/tmp/ai_harness_scratch";

pub fn run_block(block: &str) -> Result<String, String> {
    std::fs::create_dir_all(SCRATCH)
        .map_err(|e| format!("could not create {SCRATCH}: {e}"))?;
    let out = Command::new("bash")
        .arg("-c")
        .arg(block)
        .current_dir(SCRATCH)
        .output()
        .map_err(|e| format!("could not start bash: {e}"))?;
    let mut text = String::new();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stdout.is_empty() {
        text.push_str(&stdout);
    }
    if !stderr.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    if text.is_empty() {
        text.push_str("(no output)");
    }
    let code = out.status.code().unwrap_or(-1);
    Ok(format!("exit {code}\n{text}"))
}
