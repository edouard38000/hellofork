//! Jobs: long-running work (Menu, Recipe, swap, Video import, Order). Owners: ticket #3 (storage), and
//! the ticket of each job kind.

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `jobs.get`: One job, for polling.
    pub async fn get_job(&self, _id: String) -> Result<Job> {
        Err(CoreError::not_built_yet("jobs.get"))
    }
}
