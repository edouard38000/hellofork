//! Finding an Agent CLI: PATH plus the usual install folders (a desktop app on macOS starts with a short PATH,
//! so `~/.local/bin`, Homebrew, npm-global and nvm folders are searched too), then the Claude Code that ships
//! inside the Claude desktop app (searched last, so a PATH install wins), and reading its version.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Where to look for Agent CLIs, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finder {
    dirs: Vec<PathBuf>,
}

impl Finder {
    /// PATH, then the usual install folders under the person's home, then the Claude desktop app's own Claude Code
    /// (newest version first).
    pub fn from_env() -> Self {
        let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        let home = home_dir();
        if let Some(home) = &home {
            dirs.extend(usual_dirs(home));
        }
        dirs.extend(system_dirs());
        let env_dir = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        for root in desktop_claude_code_roots(
            std::env::consts::OS,
            home.as_deref(),
            env_dir("APPDATA").as_deref(),
            env_dir("LOCALAPPDATA").as_deref(),
        ) {
            dirs.extend(bundled_claude_dirs(&root));
        }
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

/// The Microsoft Store (MSIX) build of the Claude desktop app: Windows redirects its `%APPDATA%\Claude` writes into
/// this package folder under `%LOCALAPPDATA%\Packages`.
const CLAUDE_MSIX_PACKAGE: &str = "Claude_pzs8sxrjxfjjc";

/// The `claude-code` folders where the Claude desktop app keeps its own Claude Code on `os` ("macos", "windows"):
/// - macOS: `~/Library/Application Support/Claude/claude-code` (seen on a real Mac, desktop app 2026-11);
/// - Windows: `%APPDATA%\Claude\claude-code`, and the same folder redirected into the Microsoft Store package
///   (`%LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\Claude\claude-code`). Inferred from
///   Claude Code bug reports, not from an official page.
///
/// No desktop app ships on other systems. The folders are returned whether or not they exist.
pub fn desktop_claude_code_roots(
    os: &str,
    home: Option<&Path>,
    appdata: Option<&Path>,
    local_appdata: Option<&Path>,
) -> Vec<PathBuf> {
    match os {
        "macos" => home
            .map(|h| h.join("Library/Application Support/Claude/claude-code"))
            .into_iter()
            .collect(),
        "windows" => {
            let mut roots: Vec<PathBuf> = appdata
                .map(|a| a.join("Claude").join("claude-code"))
                .into_iter()
                .collect();
            if let Some(local) = local_appdata {
                roots.push(
                    local
                        .join("Packages")
                        .join(CLAUDE_MSIX_PACKAGE)
                        .join("LocalCache")
                        .join("Roaming")
                        .join("Claude")
                        .join("claude-code"),
                );
            }
            roots
        }
        _ => Vec::new(),
    }
}

/// The folders under one `claude-code` folder that may hold the desktop app's `claude`, newest version first. Each
/// version folder (`2.1.331`; names that aren't versions are skipped) is searched itself (`<version>/claude`,
/// `<version>\claude.exe` on Windows), then each build folder inside it that holds the app's `.verified` marker,
/// and that folder's macOS app bundle (`<version>/<build>/claude.app/Contents/MacOS/claude`, the layout seen on
/// macOS). Only folders that exist.
pub fn bundled_claude_dirs(root: &Path) -> Vec<PathBuf> {
    let mut versions: Vec<(semver::Version, PathBuf)> = subdirs(root)
        .into_iter()
        .filter_map(|d| {
            let name = d.file_name()?.to_str()?;
            let v = semver::Version::parse(name.trim_start_matches('v')).ok()?;
            Some((v, d))
        })
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0));
    let mut dirs = Vec::new();
    for (_, version) in versions {
        let mut builds = subdirs(&version);
        builds.sort();
        dirs.push(version);
        // A build folder counts once the desktop app has checked its download (`.verified`), so a half-downloaded
        // newest build never wins over an older, complete one.
        for build in builds.into_iter().filter(|b| b.join(".verified").is_file()) {
            let app = build.join("claude.app").join("Contents").join("MacOS");
            if app.is_dir() {
                dirs.push(app);
            }
            dirs.push(build);
        }
    }
    dirs
}

/// The folders directly inside `dir` (none when it can't be read).
fn subdirs(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default()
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
    fn desktop_roots_per_os() {
        let home = Path::new("/Users/ada");
        assert_eq!(
            desktop_claude_code_roots("macos", Some(home), None, None),
            [home.join("Library/Application Support/Claude/claude-code")]
        );
        let appdata = Path::new("/C/Users/ada/AppData/Roaming");
        let local = Path::new("/C/Users/ada/AppData/Local");
        assert_eq!(
            desktop_claude_code_roots("windows", Some(home), Some(appdata), Some(local)),
            [
                appdata.join("Claude").join("claude-code"),
                local
                    .join("Packages")
                    .join("Claude_pzs8sxrjxfjjc")
                    .join("LocalCache")
                    .join("Roaming")
                    .join("Claude")
                    .join("claude-code"),
            ]
        );
        assert!(desktop_claude_code_roots("windows", Some(home), None, None).is_empty());
        assert!(desktop_claude_code_roots("linux", Some(home), None, None).is_empty());
        assert!(desktop_claude_code_roots("macos", None, None, None).is_empty());
    }

    /// A fake `claude` (an empty executable file is enough for these: nothing runs it) at `dir/name`.
    fn touch(dir: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    // The macOS bundle's `claude` has no extension, which Windows' PATHEXT lookup wouldn't find.
    #[cfg(unix)]
    #[test]
    fn bundled_mac_layout_newest_version_first() {
        let root = tempfile::tempdir().unwrap();
        let mac = |v: &str| {
            root.path()
                .join(v)
                .join("5cdc5c10ac5c")
                .join("claude.app/Contents/MacOS")
        };
        // 2.1.99 < 2.1.331 although it sorts after it as text.
        for v in ["2.1.99", "2.1.331"] {
            touch(&mac(v), "claude");
            touch(&root.path().join(v).join("5cdc5c10ac5c"), ".verified");
        }
        std::fs::create_dir_all(root.path().join("not-a-version")).unwrap();
        std::fs::write(root.path().join(".DS_Store"), "").unwrap();

        let dirs = bundled_claude_dirs(root.path());
        assert_eq!(dirs[0], root.path().join("2.1.331"));
        assert_eq!(dirs[1], mac("2.1.331"));
        assert!(dirs.contains(&mac("2.1.99")));
        assert!(!dirs.iter().any(|d| d.ends_with("not-a-version")));
        assert_eq!(
            Finder::with_dirs(dirs).find("claude"),
            Some(mac("2.1.331").join("claude"))
        );
    }

    #[test]
    fn bundled_windows_layout_newest_version_first() {
        let root = tempfile::tempdir().unwrap();
        // `%APPDATA%\Claude\claude-code\<version>\claude.exe`; named `claude` off Windows, where PATHEXT
        // doesn't apply.
        let binary = if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        };
        touch(&root.path().join("1.0.9"), binary);
        let newest = touch(&root.path().join("1.0.10"), binary);
        let dirs = bundled_claude_dirs(root.path());
        assert_eq!(
            dirs,
            [root.path().join("1.0.10"), root.path().join("1.0.9")]
        );
        assert_eq!(Finder::with_dirs(dirs).find("claude"), Some(newest));
    }

    #[cfg(unix)]
    #[test]
    fn bundled_unverified_build_is_skipped() {
        let root = tempfile::tempdir().unwrap();
        let mac = |v: &str| {
            root.path()
                .join(v)
                .join("abc")
                .join("claude.app/Contents/MacOS")
        };
        touch(&mac("2.1.331"), "claude");
        touch(&root.path().join("2.1.331/abc"), ".verified");
        // Still downloading: no `.verified` yet.
        touch(&mac("2.2.0"), "claude");
        let dirs = bundled_claude_dirs(root.path());
        assert!(!dirs.contains(&mac("2.2.0")));
        assert_eq!(
            Finder::with_dirs(dirs).find("claude"),
            Some(mac("2.1.331").join("claude"))
        );
    }

    #[test]
    fn bundled_missing_folder_is_empty() {
        let root = tempfile::tempdir().unwrap();
        assert!(bundled_claude_dirs(&root.path().join("claude-code")).is_empty());
    }

    #[test]
    fn finder_dedupes_and_skips_empty() {
        let f = Finder::with_dirs(vec!["/a".into(), "".into(), "/a".into(), "/b".into()]);
        assert_eq!(f.dirs(), &[PathBuf::from("/a"), PathBuf::from("/b")]);
    }
}
