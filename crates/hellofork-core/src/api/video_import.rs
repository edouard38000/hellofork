//! Video import service: a Reel/TikTok/YouTube link becomes a Recipe on a week's Menu.
//! Owner: ticket #12. The work is in `crate::video`.

use super::Core;
use crate::error::{CoreError, ErrorCode, Result};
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
        let store = self.store().await?;
        // Reading a video needs a real Agent: Demo answers only from its recipe set (ticket #94).
        if store.settings().await?.agent == Some(AgentKind::Demo) {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                "Video import needs a real Agent to read the video. Pick Claude Code, Codex CLI or Gemini CLI \
                 in Settings.",
            ));
        }
        video::start(store, self.video_importer(), &url, &week).await
    }

    /// `videoImport.addToBox`: "Add to my Box" after an import: puts the Recipe on `week`'s Menu and picks it,
    /// within the Plan's recipes per week. A full week answers `full` and changes nothing; `swap_out` (one of the
    /// week's picks) makes room. No Agent runs, so it works in Demo too.
    pub async fn add_imported_to_box(
        &self,
        recipe_id: RecipeId,
        week: WeekId,
        swap_out: Option<RecipeId>,
    ) -> Result<AddToBox> {
        let store = self.store().await?;
        let mut added = crate::past_weeks::add_to_box(
            store,
            &recipe_id,
            &week,
            swap_out.as_deref(),
            crate::weeks::today(),
        )
        .await?;
        added.menu = crate::menu::annotate(store, added.menu).await?;
        Ok(added)
    }

    /// `videoImport.list`: Video imports, newest first.
    pub async fn list_video_imports(&self) -> Result<Vec<Job>> {
        video::list(self.store().await?).await
    }
}
