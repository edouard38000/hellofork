//! Video import service: a Reel/TikTok/YouTube link becomes a Recipe on a week's Menu.
//! Owner: ticket #12.

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `videoImport.start`: Starts importing `url` onto `week`'s Menu. Poll the job with `jobs.get`.
    pub async fn start_video_import(&self, _url: String, _week: WeekId) -> Result<Job> {
        Err(CoreError::not_built_yet("videoImport.start"))
    }

    /// `videoImport.list`: Video imports, newest first.
    pub async fn list_video_imports(&self) -> Result<Vec<Job>> {
        Err(CoreError::not_built_yet("videoImport.list"))
    }
}
