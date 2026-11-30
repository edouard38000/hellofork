//! Jobs: long-running work (Menu, Recipe, swap, Video import, Order). Owners: ticket #3 (storage), and
//! the ticket of each job kind.

use super::Core;
use crate::error::{CoreError, ErrorCode, Result};
use crate::types::*;

impl Core {
    /// `jobs.get`: One job, for polling.
    pub async fn get_job(&self, id: String) -> Result<Job> {
        self.store()
            .await?
            .job(&id)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, format!("job {id} not found")))
    }
}
