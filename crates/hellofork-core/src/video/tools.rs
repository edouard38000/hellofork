//! Where Video import's yt-dlp and ffmpeg come from.
//!
//! - yt-dlp: the path in [`CoreConfig::yt_dlp`] (the desktop app's bundled sidecar), else yt-dlp on PATH or in the
//!   usual install folders (Homebrew), for `hellofork-dev` and development.
//! - ffmpeg: the path in [`CoreConfig::ffmpeg`], else `<data_dir>/bin/ffmpeg`, downloaded there on first use with
//!   the `ffmpeg-sidecar` crate (a static build per platform; macOS's has no ffprobe, so the core never needs one).
//!   If that download fails, an ffmpeg already installed (PATH, Homebrew) is used instead.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use tokio::sync::Mutex;

use crate::agent::Finder;
use crate::api::CoreConfig;
use crate::error::{CoreError, ErrorCode, Result};

/// One ffmpeg download at a time, whatever starts it (the app's startup prefetch, an import).
static FFMPEG_DOWNLOAD: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

/// The yt-dlp binary to run.
pub fn yt_dlp(config: &CoreConfig) -> Result<PathBuf> {
    if let Some(p) = &config.yt_dlp {
        return Ok(p.clone());
    }
    Finder::from_env().find("yt-dlp").ok_or_else(|| {
        CoreError::new(
            ErrorCode::Upstream,
            "yt-dlp: is not installed (the desktop app ships it; for development install it, e.g. `brew install yt-dlp`)",
        )
    })
}

/// Where the downloaded ffmpeg lives: `<data_dir>/bin/ffmpeg` (`ffmpeg.exe` on Windows).
pub fn downloaded_ffmpeg(data_dir: &Path) -> PathBuf {
    data_dir.join("bin").join(if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    })
}

/// The ffmpeg binary to run, downloading it first when needed (tens of MB, once).
pub async fn ffmpeg(config: &CoreConfig) -> Result<PathBuf> {
    if let Some(p) = &config.ffmpeg {
        return Ok(p.clone());
    }
    ensure_ffmpeg(&config.data_dir).await
}

/// `<data_dir>/bin/ffmpeg`, downloaded with `ffmpeg-sidecar` if it isn't there yet. The desktop shell calls it at
/// startup so the first import doesn't wait for the download.
pub async fn ensure_ffmpeg(data_dir: &Path) -> Result<PathBuf> {
    let target = downloaded_ffmpeg(data_dir);
    if target.is_file() {
        return Ok(target);
    }
    let _one = FFMPEG_DOWNLOAD.lock().await;
    if target.is_file() {
        return Ok(target);
    }
    let dir = target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| data_dir.to_path_buf());
    let downloaded = tokio::task::spawn_blocking(move || download_into(&dir))
        .await
        .map_err(|e| CoreError::internal(format!("ffmpeg download: {e}")))?;
    // A truncated or foreign download must not be trusted forever: it has to run.
    let downloaded = match downloaded {
        Ok(()) if target.is_file() && !runs(&target).await => {
            let _ = tokio::fs::remove_file(&target).await;
            Err(anyhow::anyhow!("the downloaded ffmpeg doesn't run"))
        }
        other => other,
    };
    match downloaded {
        Ok(()) if target.is_file() => Ok(target),
        Ok(()) => installed_ffmpeg().ok_or_else(|| {
            CoreError::new(
                ErrorCode::Upstream,
                "ffmpeg: the download held no ffmpeg binary",
            )
        }),
        Err(e) => installed_ffmpeg().ok_or_else(|| {
            CoreError::new(
                ErrorCode::Upstream,
                format!("ffmpeg: couldn't download it ({e:#})"),
            )
        }),
    }
}

/// `ffmpeg -version` succeeds.
async fn runs(bin: &Path) -> bool {
    super::run::run(bin, ["-version"], std::time::Duration::from_secs(20))
        .await
        .is_ok_and(|out| out.starts_with("ffmpeg version"))
}

/// An ffmpeg already on this computer (PATH, Homebrew).
fn installed_ffmpeg() -> Option<PathBuf> {
    Finder::from_env().find("ffmpeg")
}

/// Downloads this platform's ffmpeg build into `dir` and unpacks the ffmpeg binary alone.
fn download_into(dir: &Path) -> anyhow::Result<()> {
    use ffmpeg_sidecar::download::{
        download_ffmpeg_package, ffmpeg_download_url, unpack_ffmpeg_without_extras,
    };
    std::fs::create_dir_all(dir)?;
    let url = ffmpeg_download_url()?;
    let archive = download_ffmpeg_package(url, dir)?;
    unpack_ffmpeg_without_extras(&archive, dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let bin = dir.join("ffmpeg");
        if bin.is_file() {
            std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn configured_paths_win() {
        let config = CoreConfig {
            data_dir: "/nowhere".into(),
            yt_dlp: Some("/opt/yt-dlp".into()),
            ffmpeg: Some("/opt/ffmpeg".into()),
            web_dist: None,
            agent_dirs: None,
        };
        assert_eq!(yt_dlp(&config).unwrap(), PathBuf::from("/opt/yt-dlp"));
        assert_eq!(ffmpeg(&config).await.unwrap(), PathBuf::from("/opt/ffmpeg"));
    }

    #[tokio::test]
    async fn an_ffmpeg_already_downloaded_is_used() {
        let dir = tempfile::tempdir().unwrap();
        let bin = downloaded_ffmpeg(dir.path());
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, b"").unwrap();
        assert_eq!(ensure_ffmpeg(dir.path()).await.unwrap(), bin);
    }
}
