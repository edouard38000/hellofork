//! Downloading a recipe video with yt-dlp. Lifted from the earlier recipe-video project's `media/src/ytdlp.rs` (the download flags,
//! the caption from the info json's `description`), pointed at the bundled yt-dlp sidecar and the ffmpeg the core
//! fetched, plus a best-effort second pass for subtitles and the creator's own comments (an earlier recipe tool's order:
//! caption, linked page, comments, then the video). Local files are not imported, so the earlier recipe-video project's local-file and
//! gallery-dl paths are dropped.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use super::run::{output, run};
use crate::error::{CoreError, ErrorCode, Result};
use crate::types::CookieBrowser;

/// Longest the download may take.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// Longest the subtitles-and-comments pass may take; past it the import goes on without them.
const EXTRAS_TIMEOUT: Duration = Duration::from_secs(60);
/// Longest video imported, in seconds: recipe Reels, TikToks and Shorts are far shorter.
pub const MAX_DURATION_S: u32 = 20 * 60;
/// The creator's own comments kept for the Agent.
const MAX_COMMENTS: usize = 10;
/// Subtitles longer than this are cut (a Short's are far shorter).
const MAX_SUBTITLE_CHARS: usize = 8_000;

/// What yt-dlp got for one link.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fetched {
    /// The merged mp4.
    pub path: PathBuf,
    /// The text posted with the video (the info json `description`).
    pub caption: Option<String>,
    /// The post's title (TikTok and YouTube give one; Instagram says "Video by ...").
    pub title: Option<String>,
    /// The creator's name or handle.
    pub uploader: Option<String>,
    /// The subtitles (the creator's, else automatic ones) as plain text.
    pub subtitles: Option<String>,
    /// Comments the creator wrote under their own post, oldest first.
    pub creator_comments: Vec<String>,
}

/// yt-dlp at `bin`, merging with the ffmpeg at `ffmpeg`. Browser cookies only when `cookies` is set (the
/// person's opt-in Setting).
#[derive(Debug, Clone)]
pub struct YtDlp {
    pub bin: PathBuf,
    pub ffmpeg: Option<PathBuf>,
    pub cookies: Option<CookieBrowser>,
}

impl YtDlp {
    /// Downloads `url` into `dir`: the video and its caption, then (best effort) subtitles and comments.
    pub async fn fetch(&self, url: &str, dir: &Path) -> Result<Fetched> {
        if !is_link(url) {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                format!("not a link: {url}"),
            ));
        }
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| CoreError::internal(format!("video folder: {e}")))?;
        let stdout = run(&self.bin, self.download_args(url, dir), DOWNLOAD_TIMEOUT).await?;
        let path = stdout
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::Invalid,
                    format!(
                        "This video is longer than {} minutes, or yt-dlp found no video at this link.",
                        MAX_DURATION_S / 60
                    ),
                )
            })?;
        let info = read_json(&info_json_path(&path)).await;
        let mut fetched = Fetched {
            path,
            caption: info.as_ref().and_then(caption_from_info),
            title: info.as_ref().and_then(|i| text(i, "title")),
            uploader: info
                .as_ref()
                .and_then(|i| text(i, "uploader").or_else(|| text(i, "channel"))),
            ..Fetched::default()
        };
        if wants_extras(url) {
            self.add_extras(url, dir, &mut fetched).await;
        }
        Ok(fetched)
    }

    fn download_args(&self, url: &str, dir: &Path) -> Vec<String> {
        let mut args: Vec<String> = vec![
            "--ignore-config".into(),
            "--no-progress".into(),
            "--no-playlist".into(),
            "-f".into(),
            "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/b".into(),
            "--merge-output-format".into(),
            "mp4".into(),
            "--max-filesize".into(),
            "500M".into(),
            // A recipe video is short; a long one is skipped (nothing printed) instead of timing out later.
            "--match-filter".into(),
            format!("duration <=? {MAX_DURATION_S}"),
            "--write-info-json".into(),
            "-P".into(),
            dir.to_string_lossy().into_owned(),
            "-o".into(),
            "%(id)s.%(ext)s".into(),
            // Print the final file path once it is merged and moved, and nothing else on stdout.
            "--quiet".into(),
            "--no-simulate".into(),
            "--print".into(),
            "after_move:filepath".into(),
        ];
        self.common_args(&mut args);
        args.push("--".into());
        args.push(url.to_string());
        args
    }

    /// `--ffmpeg-location` and, only when the person turned it on, `--cookies-from-browser`.
    fn common_args(&self, args: &mut Vec<String>) {
        if let Some(ffmpeg) = &self.ffmpeg {
            args.push("--ffmpeg-location".into());
            args.push(ffmpeg.to_string_lossy().into_owned());
        }
        if let Some(browser) = self.cookies {
            args.push("--cookies-from-browser".into());
            args.push(browser_name(browser).into());
        }
    }

    fn extras_args(&self, url: &str, dir: &Path) -> Vec<String> {
        let mut args: Vec<String> = vec![
            "--ignore-config".into(),
            "--no-progress".into(),
            "--no-playlist".into(),
            "--quiet".into(),
            "--skip-download".into(),
            "--write-info-json".into(),
            "--write-subs".into(),
            "--write-auto-subs".into(),
            // English, and the original language of automatic captions ("fr-orig"), never all 100+ translations.
            "--sub-langs".into(),
            "en.*,.*-orig".into(),
            "--sub-format".into(),
            "vtt/best".into(),
            "--write-comments".into(),
            "--extractor-args".into(),
            "youtube:max_comments=60,all,0,0".into(),
            "-P".into(),
            dir.to_string_lossy().into_owned(),
            "-o".into(),
            "extra.%(ext)s".into(),
        ];
        self.common_args(&mut args);
        args.push("--".into());
        args.push(url.to_string());
        args
    }

    /// Subtitles and the creator's comments. Any failure (no subtitles, comments closed, a slow page) leaves
    /// them out: the caption and the frames still go to the Agent.
    async fn add_extras(&self, url: &str, dir: &Path, fetched: &mut Fetched) {
        if output(&self.bin, self.extras_args(url, dir), EXTRAS_TIMEOUT)
            .await
            .is_err()
        {
            return;
        }
        if let Some(info) = read_json(&dir.join("extra.info.json")).await {
            fetched.creator_comments = creator_comments(&info);
        }
        fetched.subtitles = read_subtitles(dir).await;
    }
}

/// The sites Video import reads: Instagram, TikTok (and its vm./vt. short links) and YouTube. Any other host,
/// localhost included, is refused before yt-dlp runs.
pub const VIDEO_HOSTS: [&str; 4] = ["instagram.com", "tiktok.com", "youtube.com", "youtu.be"];

/// A Reel, TikTok or YouTube link yt-dlp may open: `http(s)://`, no spaces, on one of [`VIDEO_HOSTS`] (or a
/// subdomain of one).
pub fn is_link(url: &str) -> bool {
    let url = url.trim();
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    if url.contains(char::is_whitespace) {
        return false;
    }
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    VIDEO_HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// Instagram has no subtitles and shows comments only when signed in: skip the second request there, which
/// also spares its rate limit.
fn wants_extras(url: &str) -> bool {
    !url.contains("instagram.com/")
}

/// yt-dlp's name for a browser (`--cookies-from-browser`).
pub fn browser_name(b: CookieBrowser) -> &'static str {
    match b {
        CookieBrowser::Chrome => "chrome",
        CookieBrowser::Safari => "safari",
        CookieBrowser::Firefox => "firefox",
        CookieBrowser::Edge => "edge",
        CookieBrowser::Brave => "brave",
    }
}

/// `dir/<id>.mp4` → `dir/<id>.info.json` (yt-dlp's naming).
fn info_json_path(video: &Path) -> PathBuf {
    video.with_extension("info.json")
}

async fn read_json(path: &Path) -> Option<Value> {
    let raw = tokio::fs::read_to_string(path).await.ok()?;
    serde_json::from_str(&raw).ok()
}

fn text(info: &Value, key: &str) -> Option<String> {
    info.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// The caption is the info json `description`, not `title`. An empty description means no caption.
pub fn caption_from_info(info: &Value) -> Option<String> {
    text(info, "description")
}

/// The comments the creator wrote (`author_is_uploader`), at most [`MAX_COMMENTS`].
pub fn creator_comments(info: &Value) -> Vec<String> {
    info.get("comments")
        .and_then(Value::as_array)
        .map(|comments| {
            comments
                .iter()
                .filter(|c| c.get("author_is_uploader").and_then(Value::as_bool) == Some(true))
                .filter_map(|c| text(c, "text"))
                .take(MAX_COMMENTS)
                .collect()
        })
        .unwrap_or_default()
}

/// The first `extra.*.vtt` yt-dlp wrote (English first), as plain text.
async fn read_subtitles(dir: &Path) -> Option<String> {
    let mut files = Vec::new();
    let mut entries = tokio::fs::read_dir(dir).await.ok()?;
    while let Ok(Some(e)) = entries.next_entry().await {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("extra.") && name.ends_with(".vtt") {
            files.push(e.path());
        }
    }
    files.sort_by_key(|p| {
        let name = p.to_string_lossy();
        (!name.contains(".en"), name.into_owned())
    });
    for f in files {
        if let Ok(raw) = tokio::fs::read_to_string(&f).await {
            let text = vtt_text(&raw);
            if !text.is_empty() {
                return Some(text.chars().take(MAX_SUBTITLE_CHARS).collect());
            }
        }
    }
    None
}

/// A WebVTT file as plain text: no header, cue numbers, timings or tags, and no line repeated from the line
/// before (automatic captions repeat each line as the next one scrolls in).
pub fn vtt_text(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut in_note = false;
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            in_note = false;
            continue;
        }
        if in_note
            || line == "WEBVTT"
            || line.starts_with("WEBVTT ")
            || line.starts_with("Kind:")
            || line.starts_with("Language:")
            || line.contains("-->")
            || line.chars().all(|c| c.is_ascii_digit())
        {
            continue;
        }
        if line.starts_with("NOTE") || line.starts_with("STYLE") || line.starts_with("REGION") {
            in_note = true;
            continue;
        }
        let clean = strip_tags(line);
        let clean = clean.trim();
        if clean.is_empty() || lines.last().is_some_and(|l| l == clean) {
            continue;
        }
        lines.push(clean.to_string());
    }
    lines.join("\n")
}

/// Removes `<...>` tags (`<c>`, `<00:00:01.200>`) and decodes the few entities captions use.
fn strip_tags(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_tag = false;
    for c in line.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn caption_is_description_not_title() {
        let info =
            json!({"title":"Video by chef","description":"  Pasta for 2\n200 g spaghetti  "});
        assert_eq!(
            caption_from_info(&info).as_deref(),
            Some("Pasta for 2\n200 g spaghetti")
        );
    }

    #[test]
    fn empty_description_is_no_caption() {
        assert_eq!(caption_from_info(&json!({"description":""})), None);
        assert_eq!(caption_from_info(&json!({"title":"x"})), None);
    }

    #[test]
    fn info_json_sits_next_to_video() {
        assert_eq!(
            info_json_path(Path::new("/v/DQXHm2sAnaa.mp4")),
            PathBuf::from("/v/DQXHm2sAnaa.info.json")
        );
    }

    #[tokio::test]
    async fn non_url_is_invalid() {
        let y = YtDlp {
            bin: "/definitely/not/yt-dlp".into(),
            ffmpeg: None,
            cookies: None,
        };
        let err = y
            .fetch("instagram.com/reel/x", Path::new("/tmp"))
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Invalid, "{err}");
    }

    #[test]
    fn cookies_only_when_the_setting_is_on() {
        let mut y = YtDlp {
            bin: "yt-dlp".into(),
            ffmpeg: Some("/data/bin/ffmpeg".into()),
            cookies: None,
        };
        let url = "https://www.tiktok.com/@a/video/1";
        for args in [
            y.download_args(url, Path::new("/v")),
            y.extras_args(url, Path::new("/v")),
        ] {
            assert!(!args.iter().any(|a| a.contains("cookies")), "{args:?}");
            assert!(args.contains(&"--ignore-config".to_string()));
            assert!(args.contains(&"/data/bin/ffmpeg".to_string()));
            assert_eq!(args.last().map(String::as_str), Some(url));
        }
        y.cookies = Some(CookieBrowser::Firefox);
        let args = y.download_args(url, Path::new("/v"));
        let at = args
            .iter()
            .position(|a| a == "--cookies-from-browser")
            .unwrap();
        assert_eq!(args[at + 1], "firefox");
    }

    #[test]
    fn long_videos_are_skipped_by_yt_dlps_own_filter() {
        let y = YtDlp {
            bin: "yt-dlp".into(),
            ffmpeg: None,
            cookies: None,
        };
        let args = y.download_args("https://youtu.be/abc", Path::new("/v"));
        let at = args.iter().position(|a| a == "--match-filter").unwrap();
        // `<=?` lets a video with no known duration through; `|` is not yt-dlp's OR (it rejects the filter).
        assert_eq!(args[at + 1], "duration <=? 1200");
    }

    #[test]
    fn links_are_http_without_spaces() {
        assert!(is_link("https://www.tiktok.com/@a/video/1"));
        assert!(is_link("https://vm.tiktok.com/ZMabc/"));
        assert!(is_link(" https://youtu.be/abc "));
        assert!(is_link("https://www.instagram.com/reel/abc/?igsh=1"));
        assert!(is_link("https://m.youtube.com/shorts/abc"));
        assert!(!is_link("ftp://x/y"));
        assert!(!is_link("https://"));
        assert!(!is_link("https://www.tiktok.com/x y"));
        assert!(!is_link("--exec=rm"));
        // Only the video sites: no other page, no local address, no look-alike host.
        assert!(!is_link("https://a.com/recipe"));
        assert!(!is_link("http://localhost:8080/"));
        assert!(!is_link("http://127.0.0.1/"));
        assert!(!is_link("https://eviltiktok.com/x"));
        assert!(!is_link("https://tiktok.com.evil.io/x"));
        assert!(!is_link("https://www.tiktok.com@evil.io/x"));
    }

    #[test]
    fn only_the_creators_comments_count() {
        let info = json!({"comments": [
            {"author": "fan", "text": "yum", "author_is_uploader": false},
            {"author": "chef", "text": " Recipe: 200 g pasta ", "author_is_uploader": true},
            {"author": "chef", "text": "", "author_is_uploader": true}
        ]});
        assert_eq!(creator_comments(&info), vec!["Recipe: 200 g pasta"]);
        assert!(creator_comments(&json!({})).is_empty());
    }

    #[test]
    fn vtt_becomes_plain_text_without_repeats() {
        let raw = "WEBVTT\nKind: captions\nLanguage: en\n\n1\n00:00:00.000 --> 00:00:02.000 align:start\n\
                   Add <c>two</c> cups of rice\n\n00:00:02.000 --> 00:00:04.000\nAdd two cups of rice\n\
                   then the broth &amp; salt\n\nNOTE a comment\nignored\n\n00:00:04.000 --> 00:00:05.000\n\
                   <00:00:04.100><c>stir</c>\n";
        assert_eq!(
            vtt_text(raw),
            "Add two cups of rice\nthen the broth & salt\nstir"
        );
    }

    #[tokio::test]
    async fn english_subtitles_are_read_first() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("extra.fr-orig.vtt"),
            "WEBVTT\n\n00:00.000 --> 00:01.000\nbonjour\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("extra.en.vtt"),
            "WEBVTT\n\n00:00.000 --> 00:01.000\nhello\n",
        )
        .unwrap();
        assert_eq!(read_subtitles(dir.path()).await.as_deref(), Some("hello"));
    }

    #[test]
    fn instagram_skips_the_second_request() {
        assert!(!wants_extras("https://www.instagram.com/reel/DQXHm2sAnaa/"));
        assert!(wants_extras("https://www.youtube.com/shorts/abc"));
    }
}
