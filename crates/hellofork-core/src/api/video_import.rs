//! Video import service: a Reel/TikTok/YouTube link becomes a Recipe on a week's Menu.
//! Owner: ticket #12. The work is in `crate::video`.

use super::Core;
use crate::error::Result;
use crate::types::*;
use crate::video::{self, Importer};

impl Core {
    /// The yt-dlp, ffmpeg and Agent an import runs with.
    pub fn video_importer(&self) -> Importer {
        Importer {
            runner: self.agent_runner(),
            config: self.config().clone(),
        }
    }

    /// `videoImport.start`: Starts importing `url` onto `week`'s Menu. Poll the job with `jobs.get`.
    pub async fn start_video_import(&self, url: String, week: WeekId) -> Result<Job> {
        video::start(self.store().await?, self.video_importer(), &url, &week).await
    }

    /// `videoImport.list`: Video imports, newest first.
    pub async fn list_video_imports(&self) -> Result<Vec<Job>> {
        video::list(self.store().await?).await
    }
}
