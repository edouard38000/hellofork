//! Helpers shared by the core's integration tests (`tests/it/`, and `tests/whole_flow.rs`, which runs in a
//! process of its own because it sets proxy variables for the whole process).
//!
//! The fake Agent CLI: a small shell script, linked into a test's own folder as `claude`, `codex` or `gemini`, that
//! the runner finds instead of PATH. It keeps its state next to the link it ran through (`$0`), so tests don't
//! share runs. For its n-th run it:
//! - saves its pid as `pid.<n>`, its arguments one per line in `args.<n>` (and appended to `args`, every run), and
//!   the prompt it got on stdin as `prompt.<n>`;
//! - copies `last.<n>` to the file named by `--output-last-message` (Codex's answer file);
//! - waits while a `hold` file exists (the test decides when the run ends), and hangs 30 s when `hang` (or
//!   `hang.<n>`) exists;
//! - prints `out.<n>` (else `out`), writes `err.<n>` to stderr and exits with `exit.<n>` (else 0).
//!
//! `--version` prints `version` (else "1.0.0"). A run gives up when the test's folder is gone.
//!
//! The script is the committed executable `tests/common/fake-agent` and each test links to it: an executable
//! written while another test thread forks a child can't be run until that child execs ("Text file busy" on
//! Linux), and in one test binary some test is always forking, so no test writes it.
#![cfg(unix)]
// Each test binary uses only some of these.
#![allow(dead_code)]

pub mod jobs;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The fake Agent CLI: `tests/common/fake-agent`, committed executable.
pub fn shared_agent() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/common/fake-agent")
}

/// Puts the fake Agent CLI in `dir` as `binary` (`claude`, `codex` or `gemini`).
pub fn link_agent(dir: &Path, binary: &str) {
    std::os::unix::fs::symlink(shared_agent(), dir.join(binary)).unwrap();
}

/// Asserts that the fake Claude's n-th run in `dir` could use no tool at all: no built-in one (`--tools ""`), none
/// pre-approved, and none of the person's own MCP servers (connectors) loaded.
pub fn assert_no_tools(dir: &Path, n: usize) {
    let text = std::fs::read_to_string(dir.join(format!("args.{n}"))).unwrap();
    let args: Vec<&str> = text.lines().collect();
    let tools = args.iter().position(|a| *a == "--tools");
    assert_eq!(
        tools.map(|at| args[at + 1]),
        Some(""),
        "run {n} may use tools: {args:?}"
    );
    assert!(!args.contains(&"--allowedTools"), "run {n}: {args:?}");
    assert!(
        args.contains(&"--strict-mcp-config"),
        "run {n} loads the person's MCP servers: {args:?}"
    );
}

/// Writes `text` as an executable script, keeping the "text file busy" window against tests forking in parallel
/// short: write a temp file, close it, then rename it into place.
pub fn script(path: &Path, text: &str) {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).unwrap();
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&tmp, path).unwrap();
}

/// Whether the process runs (a zombie, ended but not yet reaped by its parent, counts as gone).
pub fn alive(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};
    let pid = Pid::from_u32(pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(pid)
        .is_some_and(|p| p.status() != ProcessStatus::Zombie)
}

/// Waits up to `limit` for `done` (blocking: for checks outside a runtime).
pub fn wait_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}
