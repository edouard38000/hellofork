//! Keyframes from a recipe video with ffmpeg. Lifted from the earlier recipe-video project's `media/src/ffmpeg.rs` (scene-change picks
//! with the opening and the last shot, the uniform fallback, the frame size rules, the JPEG size cap and their
//! tests). Changes: the ffmpeg binary is a path from the core's config, the probe reads ffmpeg's own stream
//! listing (the ffmpeg-sidecar download for macOS carries no ffprobe), and there is no audio track to extract
//! (HelloFork reads the subtitles instead of transcribing).

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::run::{output, run, tool_error};
use crate::error::{CoreError, ErrorCode, Result};

/// Hard cap on keyframes per video.
pub const MAX_KEYFRAMES: usize = 8;
/// Smallest allowed side of a keyframe, in px.
pub const MIN_SIDE: u32 = 280;
/// Largest allowed side of a keyframe, in px.
pub const MAX_SIDE: u32 = 1568;
/// The long side we aim for: 720×1280 for a 9:16 Reel.
const TARGET_LONG_SIDE: f64 = 1280.0;
/// Scene-change score above which a frame counts as a new shot.
const SCENE_THRESHOLD: f64 = 0.2;
/// Two picks closer than this (seconds) are the same moment; keep the stronger.
const MIN_GAP_S: f64 = 0.5;
/// Fewer scene picks than this and we sample uniformly instead (single-shot talking heads).
const MIN_SCENE_PICKS: usize = 3;
/// Keep frames small; re-encode at lower quality above this.
const MAX_JPEG_BYTES: u64 = 120_000;
/// Longest one ffmpeg run may take (the scene pass reads the whole video).
const RUN_TIMEOUT: Duration = Duration::from_secs(3 * 60);

/// One frame written to disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyframe {
    pub path: PathBuf,
    /// 0, 1, 2... in video order.
    pub index: usize,
}

/// ffmpeg at `bin`.
#[derive(Debug, Clone)]
pub struct Ffmpeg {
    pub bin: PathBuf,
}

/// Everything one extraction produced.
#[derive(Debug, Clone, PartialEq)]
pub struct Extraction {
    pub keyframes: Vec<Keyframe>,
    /// Timestamp (s) of each keyframe, same order as `keyframes`.
    pub keyframe_times: Vec<f64>,
    pub duration_s: f64,
    /// Size of every keyframe.
    pub frame_width: u32,
    pub frame_height: u32,
    /// `scene` when scene detection found enough cuts, else `uniform`.
    pub selection: &'static str,
}

impl Ffmpeg {
    pub fn new(bin: impl Into<PathBuf>) -> Self {
        Self { bin: bin.into() }
    }

    /// Writes up to [`MAX_KEYFRAMES`] scene-change keyframes of `video` into `out_dir` as `kf_00.jpg`, ...
    pub async fn keyframes_into(&self, video: &Path, out_dir: &Path) -> Result<Extraction> {
        if !tokio::fs::try_exists(video).await.unwrap_or(false) {
            return Err(CoreError::new(
                ErrorCode::NotFound,
                format!("video file {} not found", video.display()),
            ));
        }
        create_dir(out_dir).await?;
        let probe = self.probe(video).await?;
        // The scene pass reads the whole video; if it fails or runs out of time, spread the frames evenly.
        let scenes = self.scene_scores(video).await.unwrap_or_default();
        let (times, selection) = match pick_scene_times(&scenes, MAX_KEYFRAMES) {
            t if t.len() >= MIN_SCENE_PICKS => (t, "scene"),
            _ => (uniform_times(probe.duration_s, MAX_KEYFRAMES), "uniform"),
        };
        let (keyframes, keyframe_times, (w, h)) = self
            .write_frames(video, &probe, &times, out_dir, "kf")
            .await?;
        Ok(Extraction {
            keyframes,
            keyframe_times,
            duration_s: round3(probe.duration_s),
            frame_width: w,
            frame_height: h,
            selection,
        })
    }

    /// Keyframes spread evenly over the whole video, ignoring scene cuts, into `out_dir` as
    /// `kf_uniform_00.jpg`, ... For a video with no caption and no subtitles the evidence is mid-video
    /// (ingredients laid out, going into the pan), not at the cuts.
    pub async fn uniform_keyframes_into(
        &self,
        video: &Path,
        out_dir: &Path,
    ) -> Result<Vec<Keyframe>> {
        create_dir(out_dir).await?;
        let probe = self.probe(video).await?;
        let times = uniform_times(probe.duration_s, MAX_KEYFRAMES);
        let (keyframes, _, _) = self
            .write_frames(video, &probe, &times, out_dir, "kf_uniform")
            .await?;
        Ok(keyframes)
    }

    /// Writes one JPEG per time in `times` as `<prefix>_00.jpg`, ... Returns the keyframes, the timestamps
    /// actually used and the frame size.
    async fn write_frames(
        &self,
        video: &Path,
        probe: &Probe,
        times: &[f64],
        out_dir: &Path,
        prefix: &str,
    ) -> Result<(Vec<Keyframe>, Vec<f64>, (u32, u32))> {
        let (w, h) = frame_size(probe.width, probe.height);
        let mut keyframes = Vec::with_capacity(times.len());
        let mut keyframe_times = Vec::with_capacity(times.len());
        for (index, &t) in times.iter().enumerate() {
            // Land just after the cut: the cut frame itself is often mid-transition.
            let at = if t > 0.0 {
                (t + 0.15).min((probe.duration_s - 0.05).max(0.0))
            } else {
                0.0
            };
            let path = out_dir.join(format!("{prefix}_{index:02}.jpg"));
            self.extract_frame(video, at, w, h, &path).await?;
            keyframes.push(Keyframe { path, index });
            keyframe_times.push(round3(at));
        }
        Ok((keyframes, keyframe_times, (w, h)))
    }

    /// The video's display size, length and audio, from ffmpeg's listing of its input.
    async fn probe(&self, video: &Path) -> Result<Probe> {
        // Decoding nothing (`-t 0`) makes ffmpeg list the input on stderr and exit 0.
        let out = output(
            &self.bin,
            [
                "-hide_banner".as_ref(),
                "-nostdin".as_ref(),
                "-i".as_ref(),
                video.as_os_str(),
                "-t".as_ref(),
                "0".as_ref(),
                "-f".as_ref(),
                "null".as_ref(),
                "-".as_ref(),
            ],
            RUN_TIMEOUT,
        )
        .await?;
        parse_probe(&out.stderr)
            .map_err(|m| tool_error(&self.bin, format!("{}: {m}", video.display())))
    }

    /// `(pts_time, scene_score)` for every frame above [`SCENE_THRESHOLD`].
    async fn scene_scores(&self, video: &Path) -> Result<Vec<(f64, f64)>> {
        let filter = format!("select='gt(scene,{SCENE_THRESHOLD})',metadata=print:file=-");
        let out = run(
            &self.bin,
            [
                "-hide_banner".as_ref(),
                "-nostdin".as_ref(),
                "-nostats".as_ref(),
                "-loglevel".as_ref(),
                "error".as_ref(),
                "-i".as_ref(),
                video.as_os_str(),
                "-vf".as_ref(),
                filter.as_ref(),
                "-an".as_ref(),
                "-fps_mode".as_ref(),
                "vfr".as_ref(),
                "-f".as_ref(),
                "null".as_ref(),
                "-".as_ref(),
            ],
            RUN_TIMEOUT,
        )
        .await?;
        Ok(parse_scene_scores(&out))
    }

    async fn extract_frame(&self, video: &Path, at: f64, w: u32, h: u32, out: &Path) -> Result<()> {
        let at = format!("{at:.3}");
        let scale = format!("scale={w}:{h}");
        for q in ["4", "7", "11"] {
            run(
                &self.bin,
                [
                    "-hide_banner".as_ref(),
                    "-nostdin".as_ref(),
                    "-loglevel".as_ref(),
                    "error".as_ref(),
                    "-y".as_ref(),
                    "-ss".as_ref(),
                    at.as_ref(),
                    "-i".as_ref(),
                    video.as_os_str(),
                    "-frames:v".as_ref(),
                    "1".as_ref(),
                    "-vf".as_ref(),
                    scale.as_ref(),
                    "-q:v".as_ref(),
                    q.as_ref(),
                    out.as_os_str(),
                ],
                RUN_TIMEOUT,
            )
            .await?;
            match tokio::fs::metadata(out).await {
                Ok(m) if m.len() <= MAX_JPEG_BYTES => break,
                Ok(_) => {}
                Err(_) => break,
            }
        }
        if !tokio::fs::try_exists(out).await.unwrap_or(false) {
            return Err(tool_error(
                &self.bin,
                format!("no frame written at {at}s from {}", video.display()),
            ));
        }
        Ok(())
    }
}

async fn create_dir(dir: &Path) -> Result<()> {
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(|e| CoreError::internal(format!("frames folder {}: {e}", dir.display())))
}

// ---------- probe ----------

#[derive(Debug, Clone, PartialEq)]
struct Probe {
    /// Display size, rotation applied.
    width: u32,
    height: u32,
    duration_s: f64,
    has_audio: bool,
}

/// Parses ffmpeg's listing of its first input:
///
/// ```text
///   Duration: 00:00:12.50, start: 0.000000, bitrate: 41 kb/s
///   Stream #0:0[0x1](und): Video: h264 (avc1 / 0x31637661), yuv420p, 1920x1080 [SAR 1:1 DAR 16:9], ...
///       Side data:
///         displaymatrix: rotation of -90.00 degrees
///   Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, mono, fltp, 69 kb/s
/// ```
fn parse_probe(raw: &str) -> std::result::Result<Probe, String> {
    let input: Vec<&str> = raw
        .lines()
        .take_while(|l| !l.starts_with("Output #") && !l.starts_with("Stream mapping"))
        .collect();
    let duration_s = input
        .iter()
        .find_map(|l| l.trim().strip_prefix("Duration: "))
        .and_then(|d| d.split(',').next())
        .and_then(parse_clock)
        .ok_or("no duration")?;
    let video_at = input
        .iter()
        .position(|l| is_stream(l, "Video"))
        .ok_or("no video stream")?;
    let (mut width, mut height) = input[video_at]
        .split([',', ' '])
        .find_map(size_token)
        .ok_or("no width and height")?;
    let rotation = input[video_at + 1..]
        .iter()
        .take_while(|l| !l.trim_start().starts_with("Stream #"))
        .find_map(|l| {
            let l = l.trim();
            l.strip_prefix("displaymatrix: rotation of ")
                .and_then(|r| r.split_whitespace().next())
                .and_then(|r| r.parse::<f64>().ok())
                .or_else(|| {
                    l.strip_prefix("rotate")
                        .and_then(|r| r.trim_start().strip_prefix(':'))
                        .and_then(|r| r.trim().parse::<f64>().ok())
                })
        })
        .unwrap_or(0.0);
    if (rotation.round() as i64).abs() % 180 == 90 {
        std::mem::swap(&mut width, &mut height);
    }
    let has_audio = input.iter().any(|l| is_stream(l, "Audio"));
    Ok(Probe {
        width,
        height,
        duration_s,
        has_audio,
    })
}

/// A `Stream #0:N...: <kind>:` line.
fn is_stream(line: &str, kind: &str) -> bool {
    let l = line.trim_start();
    l.starts_with("Stream #") && l.contains(&format!(": {kind}:"))
}

/// "1080x1920" (both sides at least 1, no leading zero, so a codec tag like "0x31637661" doesn't count).
fn size_token(token: &str) -> Option<(u32, u32)> {
    let (w, h) = token.trim().split_once('x')?;
    if w.starts_with('0') || h.starts_with('0') {
        return None;
    }
    let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

/// "00:01:02.50" → 62.5.
fn parse_clock(s: &str) -> Option<f64> {
    let mut total = 0.0;
    for part in s.trim().split(':') {
        total = total * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(total)
}

// ---------- keyframes ----------

/// Parses `metadata=print` output: a `frame:N pts:P pts_time:T` line, then `lavfi.scene_score=S`.
fn parse_scene_scores(raw: &str) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut time = None;
    for line in raw.lines() {
        if let Some(t) = line
            .split_whitespace()
            .find_map(|w| w.strip_prefix("pts_time:"))
        {
            time = t.parse::<f64>().ok();
        } else if let Some(s) = line.trim().strip_prefix("lavfi.scene_score=")
            && let (Some(t), Ok(s)) = (time.take(), s.parse::<f64>())
        {
            out.push((t, s));
        }
    }
    out
}

/// The opening frame plus the strongest scene changes, at most `cap`, no two within [`MIN_GAP_S`], in time
/// order.
fn pick_scene_times(scenes: &[(f64, f64)], cap: usize) -> Vec<f64> {
    // The opening and the last shot always count: the last shot is usually the finished dish, the dish
    // photo's best frame.
    let last = scenes.iter().map(|&(t, _)| t).max_by(f64::total_cmp);
    let mut ranked: Vec<(f64, f64)> = std::iter::once((0.0, f64::INFINITY))
        .chain(last.map(|t| (t, f64::INFINITY)))
        .chain(scenes.iter().copied())
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut picked: Vec<f64> = Vec::with_capacity(cap);
    for (t, _) in ranked {
        if picked.len() == cap {
            break;
        }
        if picked.iter().all(|p| (p - t).abs() >= MIN_GAP_S) {
            picked.push(t);
        }
    }
    picked.sort_by(f64::total_cmp);
    picked
}

/// About one frame every 2 s, between 3 and `cap`, centred in their slots.
fn uniform_times(duration_s: f64, cap: usize) -> Vec<f64> {
    let n = ((duration_s / 2.0).round() as usize).clamp(MIN_SCENE_PICKS, cap);
    (0..n)
        .map(|i| (i as f64 + 0.5) * duration_s / n as f64)
        .collect()
}

/// Keyframe size for a `w`×`h` source: long side 1280, both sides within [`MIN_SIDE`]–[`MAX_SIDE`], even
/// numbers, aspect kept. Extreme aspect ratios favour the max.
pub fn frame_size(w: u32, h: u32) -> (u32, u32) {
    let (long, short) = (w.max(h).max(1) as f64, w.min(h).max(1) as f64);
    let mut s = TARGET_LONG_SIDE / long;
    if short * s < MIN_SIDE as f64 {
        s = MIN_SIDE as f64 / short;
    }
    if long * s > MAX_SIDE as f64 {
        s = MAX_SIDE as f64 / long;
    }
    let even = |x: f64| ((x / 2.0).round() as u32 * 2).max(2);
    (even(w as f64 * s), even(h as f64 * s))
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reel_scales_to_720p() {
        assert_eq!(frame_size(1080, 1920), (720, 1280));
        assert_eq!(frame_size(720, 1280), (720, 1280));
        assert_eq!(frame_size(1920, 1080), (1280, 720));
    }

    #[test]
    fn sizes_stay_within_bounds() {
        for (w, h) in [
            (160, 120),
            (100, 100),
            (3840, 2160),
            (640, 160),
            (1080, 1350),
        ] {
            let (fw, fh) = frame_size(w, h);
            for side in [fw, fh] {
                assert!(
                    (MIN_SIDE..=MAX_SIDE).contains(&side),
                    "{w}x{h} -> {fw}x{fh}"
                );
            }
        }
    }

    #[test]
    fn parses_metadata_print() {
        let raw = "frame:0    pts:40960   pts_time:3.2\nlavfi.scene_score=0.734923\n\
                   frame:1    pts:81920   pts_time:6.4\nlavfi.scene_score=0.41\n";
        assert_eq!(parse_scene_scores(raw), vec![(3.2, 0.734923), (6.4, 0.41)]);
    }

    #[test]
    fn picks_opening_plus_strongest_in_time_order() {
        let scenes: Vec<(f64, f64)> = (1..=12).map(|i| (i as f64, i as f64 / 20.0)).collect();
        let picked = pick_scene_times(&scenes, 4);
        assert_eq!(picked, vec![0.0, 10.0, 11.0, 12.0]);
    }

    #[test]
    fn the_last_cut_always_counts() {
        // The last shot (a weak cut to the plated dish) beats stronger mid-video cuts.
        let scenes = [(2.0, 0.9), (4.0, 0.8), (6.0, 0.7), (7.2, 0.25)];
        assert_eq!(pick_scene_times(&scenes, 3), vec![0.0, 2.0, 7.2]);
    }

    #[test]
    fn close_cuts_count_once() {
        let picked = pick_scene_times(&[(2.0, 0.9), (2.1, 0.8), (5.0, 0.5)], 8);
        assert_eq!(picked, vec![0.0, 2.0, 5.0]);
    }

    #[test]
    fn uniform_fallback_is_between_3_and_cap() {
        assert_eq!(uniform_times(2.0, 8).len(), 3);
        assert_eq!(uniform_times(60.0, 8).len(), 8);
        assert!(
            uniform_times(60.0, 8)
                .iter()
                .all(|t| (0.0..60.0).contains(t))
        );
    }

    const LISTING: &str = "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'reel.mp4':
  Metadata:
    major_brand     : isom
  Duration: 00:00:12.50, start: 0.000000, bitrate: 1405 kb/s
  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709, progressive), 1920x1080 [SAR 1:1 DAR 16:9], 1270 kb/s, 30 fps, 30 tbr, 15360 tbn (default)
      Metadata:
        handler_name    : VideoHandler
      Side data:
        displaymatrix: rotation of -90.00 degrees
  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, stereo, fltp, 128 kb/s (default)
Stream mapping:
  Stream #0:0 -> #0:0 (h264 (native) -> wrapped_avframe (native))
Output #0, null, to 'pipe:':
  Stream #0:0: Video: wrapped_avframe, yuv420p, 1080x1920
";

    #[test]
    fn probe_swaps_rotated_sides() {
        let p = parse_probe(LISTING).unwrap();
        assert_eq!(
            (p.width, p.height, p.duration_s, p.has_audio),
            (1080, 1920, 12.5, true)
        );
    }

    #[test]
    fn probe_reads_an_upright_silent_video() {
        let raw = "  Duration: 00:01:02.04, start: 0.000000, bitrate: 41 kb/s\n  \
                   Stream #0:0: Video: mpeg4 (Simple Profile) (mp4v / 0x7634706D), yuv420p, 160x120 [SAR 1:1 DAR 4:3], 10 fps\n";
        let p = parse_probe(raw).unwrap();
        assert_eq!(
            (p.width, p.height, p.duration_s, p.has_audio),
            (160, 120, 62.04, false)
        );
        assert_eq!(
            parse_probe("  Duration: N/A, bitrate: N/A\n"),
            Err("no duration".into())
        );
        assert_eq!(
            parse_probe("  Duration: 00:00:01.00, start: 0\n  Stream #0:0: Audio: aac\n"),
            Err("no video stream".into())
        );
    }
}
