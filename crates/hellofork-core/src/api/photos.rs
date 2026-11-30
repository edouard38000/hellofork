//! Photos service: a dish photo for a search phrase, Pexels with the person's key, else Openverse.
//! Owner: ticket #6.

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `photos.find`: The best landscape photo for `query`, with credit and source, or `None`.
    pub async fn find_photo(&self, _query: String) -> Result<Option<Photo>> {
        Err(CoreError::not_built_yet("photos.find"))
    }
}
