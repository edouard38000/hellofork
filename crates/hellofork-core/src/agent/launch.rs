//! Opening things for the person: the official install or sign-in command in a terminal window they see, and
//! links in their browser. HelloFork starts the command and steps back; it never reads what the person types.

use std::process::{Command, Stdio};

use crate::error::{CoreError, ErrorCode, Result};

/// The program and arguments that open a visible terminal running `command` on `os` ("macos", "windows",
/// "linux"), or `None` where HelloFork can't open one.
pub fn terminal_command(os: &str, command: &str) -> Option<(String, Vec<String>)> {
    match os {
        "macos" => {
            let escaped = command.replace('\\', "\\\\").replace('"', "\\\"");
            Some((
                "osascript".to_string(),
                vec![
                    "-e".to_string(),
                    "tell application \"Terminal\" to activate".to_string(),
                    "-e".to_string(),
                    format!("tell application \"Terminal\" to do script \"{escaped}\""),
                ],
            ))
        }
        // One raw command line for cmd.exe (Rust's argument quoting uses backslashes cmd doesn't read). The
        // command is double-quoted so cmd leaves its `|` to PowerShell; HelloFork's commands hold no `"`.
        "windows" => Some((
            "cmd".to_string(),
            vec![format!(
                "/C start \"HelloFork\" powershell -NoExit -Command \"{}\"",
                command.replace('"', "'")
            )],
        )),
        "linux" => Some((
            "x-terminal-emulator".to_string(),
            vec![
                "-e".to_string(),
                "sh".to_string(),
                "-c".to_string(),
                format!("{command}; exec sh"),
            ],
        )),
        _ => None,
    }
}

/// Runs `command` in a new terminal window. False when no terminal could be opened.
pub fn run_in_terminal(command: &str) -> bool {
    let Some((program, args)) = terminal_command(std::env::consts::OS, command) else {
        return false;
    };
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for a in &args {
            cmd.raw_arg(a);
        }
    }
    #[cfg(not(windows))]
    cmd.args(args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if std::env::consts::OS == "macos" {
        // osascript returns as soon as Terminal has the script.
        cmd.status().map(|s| s.success()).unwrap_or(false)
    } else {
        cmd.spawn().is_ok()
    }
}

/// Opens an http(s) link in the person's browser. Other schemes are refused.
pub fn open_url(url: &str) -> Result<()> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err(CoreError::new(
            ErrorCode::Invalid,
            format!("only web links can be opened, not {url}"),
        ));
    }
    open::that_detached(url)
        .map_err(|e| CoreError::internal(format!("couldn't open {url} in the browser: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_escapes_quotes() {
        let (p, a) = terminal_command("macos", r#"echo "hi""#).unwrap();
        assert_eq!(p, "osascript");
        assert_eq!(
            a[3],
            r#"tell application "Terminal" to do script "echo \"hi\"""#
        );
    }

    #[test]
    fn windows_uses_powershell() {
        let (p, a) =
            terminal_command("windows", "irm https://claude.ai/install.ps1 | iex").unwrap();
        assert_eq!(p, "cmd");
        assert_eq!(
            a,
            [
                "/C start \"HelloFork\" powershell -NoExit -Command \"irm https://claude.ai/install.ps1 | iex\""
            ]
        );
        assert!(terminal_command("plan9", "x").is_none());
    }

    #[test]
    fn only_web_links_open() {
        assert_eq!(
            open_url("file:///etc/passwd").unwrap_err().code,
            ErrorCode::Invalid
        );
        assert_eq!(
            open_url("javascript:alert(1)").unwrap_err().code,
            ErrorCode::Invalid
        );
    }
}
