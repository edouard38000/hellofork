//! Running a local tool (yt-dlp, ffmpeg) and turning its failures into clear `upstream` errors.
//! Lifted from the earlier recipe-video project's `media/src/run.rs`: the program is a path (the sidecar or the downloaded ffmpeg)
//! instead of a name on PATH, and every run has a time limit.

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::error::{CoreError, ErrorCode, Result};

/// What a finished run printed.
pub(crate) struct Output {
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
    pub status: String,
}

/// Runs `program args...` within `timeout`, returns stdout on success. A missing binary, a timeout or a
/// non-zero exit becomes an `upstream` error that names the tool and the end of its error output.
pub(crate) async fn run<I, S>(program: &Path, args: I, timeout: Duration) -> Result<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let out = output(program, args, timeout).await?;
    if !out.success {
        let tail: Vec<&str> = out.stderr.lines().rev().take(6).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        return Err(tool_error(
            program,
            format!("exited with {}: {}", out.status, tail.join(" | ")),
        ));
    }
    Ok(out.stdout)
}

/// Runs `program args...` within `timeout` and returns what it printed, whatever its exit status.
pub(crate) async fn output<I, S>(program: &Path, args: I, timeout: Duration) -> Result<Output>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // Its own process group, so a timeout also ends what the tool started (yt-dlp's ffmpeg merge).
    #[cfg(unix)]
    cmd.process_group(0);
    let child = cmd.spawn().map_err(|e| match e.kind() {
        ErrorKind::NotFound => tool_error(program, "is not installed".to_string()),
        _ => tool_error(program, e.to_string()),
    })?;
    let mut group = ProcessGroup(child.id());
    let out = match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(out) => {
            // Finished: nothing left to kill (and its id may be reused).
            group.0 = None;
            out.map_err(|e| tool_error(program, e.to_string()))?
        }
        Err(_) => {
            return Err(tool_error(
                program,
                format!("took longer than {} seconds", timeout.as_secs()),
            ));
        }
    };
    Ok(Output {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        success: out.status.success(),
        status: out.status.to_string(),
    })
}

/// Kills a tool's whole process group when dropped while it still runs (a timeout).
struct ProcessGroup(Option<u32>);

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        #[cfg(unix)]
        if let Some(pid) = self.0.and_then(|p| i32::try_from(p).ok())
            && pid > 0
        {
            // SAFETY: kill(2) with a negative pid signals the process group we created; no memory is touched.
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
            }
        }
    }
}

/// "yt-dlp: exited with ..." (the tool's file name, not its whole path).
pub(crate) fn tool_error(program: &Path, message: String) -> CoreError {
    CoreError::new(
        ErrorCode::Upstream,
        format!("{}: {message}", tool_name(program)),
    )
}

pub(crate) fn tool_name(program: &Path) -> String {
    program
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| program.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_missing_tool_is_a_clear_upstream_error() {
        let err = run(
            Path::new("/definitely/not/here/yt-dlp"),
            ["--version"],
            Duration::from_secs(5),
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::Upstream);
        assert_eq!(err.message, "yt-dlp: is not installed");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_timeout_ends_the_tool() {
        let err = run(Path::new("/bin/sleep"), ["5"], Duration::from_millis(200))
            .await
            .unwrap_err();
        assert_eq!(err.message, "sleep: took longer than 0 seconds");
    }
}
