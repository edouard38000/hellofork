//! Settings service: the Agent, reach result, Store, cookie opt-in and Pantry staples, stored locally.
//! Owners: ticket #3 (storage), #5 (Agent, Store), #12 (cookies).

use super::Core;
use crate::error::Result;
use crate::types::*;

impl Core {
    /// `settings.get`: The saved Settings (defaults before onboarding).
    pub async fn get_settings(&self) -> Result<Settings> {
        self.store().await?.settings().await
    }

    /// `settings.update`: Changes the fields present in `patch`.
    pub async fn update_settings(&self, patch: SettingsPatch) -> Result<Settings> {
        self.store().await?.update_settings(patch).await
    }

    /// `settings.openExternal`: Opens a link in the person's browser (checkout link, connector setup, Instacart search).
    /// Only http(s) links open (ticket #5: the connector setup and install pages need it).
    pub async fn open_external(&self, url: String) -> Result<()> {
        crate::agent::open_url(&url)
    }
}
