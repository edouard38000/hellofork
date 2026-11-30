//! Settings service: the Agent, reach result, Store, Pexels key, cookie opt-in and Pantry staples, stored
//! locally. Owners: ticket #3 (storage), #5 (Agent, Store), #6 (Pexels key), #12 (cookies).

use super::Core;
use crate::error::{CoreError, Result};
use crate::types::*;

impl Core {
    /// `settings.get`: The saved Settings (defaults before onboarding).
    pub async fn get_settings(&self) -> Result<Settings> {
        Err(CoreError::not_built_yet("settings.get"))
    }

    /// `settings.update`: Changes the fields present in `patch`.
    pub async fn update_settings(&self, _patch: SettingsPatch) -> Result<Settings> {
        Err(CoreError::not_built_yet("settings.update"))
    }

    /// `settings.setPexelsKey`: Saves (or clears, with `None`) the person's Pexels key. Never returned.
    pub async fn set_pexels_key(&self, _key: Option<String>) -> Result<Settings> {
        Err(CoreError::not_built_yet("settings.setPexelsKey"))
    }

    /// `settings.openExternal`: Opens a link in the person's browser (checkout link, connector setup, Instacart search).
    pub async fn open_external(&self, _url: String) -> Result<()> {
        Err(CoreError::not_built_yet("settings.openExternal"))
    }
}
