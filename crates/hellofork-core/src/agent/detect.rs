//! Finding an Agent CLI: PATH plus the usual install folders (a desktop app on macOS starts with a short PATH,
//! so `~/.local/bin`, Homebrew, npm-global and nvm folders are searched too), and reading its version.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Where to look for Agent CLIs, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finder {
    dirs: Vec<PathBuf>,
}

impl Finder {
    /// PATH, then the usual install folders under the person's home.
    pub fn from_env() -> Self {
        let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        if let Some(home) = home_dir() {
            dirs.extend(usual_dirs(&home));
        }
        dirs.extend(system_dirs());
        Self::with_dirs(dirs)
    }

    /// Only these folders (tests put a fake Agent CLI in a temp folder).
    pub fn with_dirs(dirs: Vec<PathBuf>) -> Self {
        let mut seen = Vec::new();
        for d in dirs {
            if !d.as_os_str().is_empty() && !seen.contains(&d) {
                seen.push(d);
            }
        }
        Self { dirs: seen }
    }

    pub fn dirs(&self) -> &[PathBuf] {
        &self.dirs
    }

    /// The binary's full path, if it is in one of the folders (Windows: `.cmd`/`.exe` through PATHEXT).
    pub fn find(&self, binary: &str) -> Option<PathBuf> {
        let paths = std::env::join_paths(&self.dirs).ok()?;
        let cwd = std::env::temp_dir();
        which::which_in(binary, Some(paths), cwd).ok()
    }

    /// PATH for the Agent's process: the binary's own folder first (an npm-installed CLI is a Node script whose
    /// `#!/usr/bin/env node` needs `node` from the same folder), then every folder we search.
    pub fn child_path(&self, binary: &Path) -> OsString {
        let mut dirs: Vec<PathBuf> = binary.parent().map(Path::to_path_buf).into_iter().collect();
        dirs.extend(self.dirs.iter().cloned());
        std::env::join_paths(dirs).unwrap_or_default()
    }
}

pub(crate) fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// The usual per-user install folders of Claude Code, Codex CLI and Gemini CLI (native installers, npm, bun,
/// volta, nvm), newest nvm Node first.
pub fn usual_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = [
        ".local/bin",
        ".claude/local",
        ".npm-global/bin",
        ".npm/bin",
        ".bun/bin",
        ".volta/bin",
        ".yarn/bin",
        "bin",
    ]
    .iter()
    .map(|d| home.join(d))
    .collect();
    if let Ok(entries) = std::fs::read_dir(home.join(".nvm/versions/node")) {
        let mut nodes: Vec<PathBuf> = entries.flatten().map(|e| e.path().join("bin")).collect();
        nodes.sort_by(|a, b| b.cmp(a));
        dirs.extend(nodes);
    }
    if cfg!(windows) {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            dirs.push(PathBuf::from(appdata).join("npm"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("Programs").join("claude"));
        }
    }
    dirs
}

fn system_dirs() -> Vec<PathBuf> {
    if cfg!(windows) {
        Vec::new()
    } else {
        ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]
            .iter()
            .map(PathBuf::from)
            .collect()
    }
}

/// The first version-looking word of `--version`'s output ("2.4.0 (Claude Code)" → "2.4.0").
pub fn parse_version(output: &str) -> Option<String> {
    output
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .map(|w| w.trim_start_matches('v'))
        .find(|w| {
            w.contains('.')
                && w.chars().next().is_some_and(|c| c.is_ascii_digit())
                && w.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '+')
        })
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(
            parse_version("2.4.0 (Claude Code)").as_deref(),
            Some("2.4.0")
        );
        assert_eq!(parse_version("codex-cli 0.98.0").as_deref(), Some("0.98.0"));
        assert_eq!(parse_version("v0.21.3\n").as_deref(), Some("0.21.3"));
        assert_eq!(parse_version("no version here"), None);
    }

    #[test]
    fn usual_dirs_include_nvm_newest_first() {
        let home = tempfile::tempdir().unwrap();
        for v in ["v20.1.0", "v22.3.0"] {
            std::fs::create_dir_all(home.path().join(".nvm/versions/node").join(v).join("bin"))
                .unwrap();
        }
        let dirs = usual_dirs(home.path());
        assert!(dirs.contains(&home.path().join(".local/bin")));
        let nvm: Vec<_> = dirs
            .iter()
            .filter(|d| d.to_string_lossy().contains(".nvm"))
            .collect();
        assert_eq!(nvm.len(), 2);
        assert!(nvm[0].to_string_lossy().contains("v22.3.0"));
    }

    #[test]
    fn finder_dedupes_and_skips_empty() {
        let f = Finder::with_dirs(vec!["/a".into(), "".into(), "/a".into(), "/b".into()]);
        assert_eq!(f.dirs(), &[PathBuf::from("/a"), PathBuf::from("/b")]);
    }
}
