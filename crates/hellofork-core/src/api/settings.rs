//! Settings service: the Agent, reach result, Store, Pexels key, cookie opt-in and Pantry staples, stored
//! locally. Owners: ticket #3 (storage), #5 (Agent, Store), #6 (Pexels key), #12 (cookies).

use super::Core;
use crate::error::Result;
use crate::photos::PexelsKeyStore;
use crate::types::*;

impl Core {
    /// `settings.get`: The saved Settings (defaults before onboarding). `pexelsKeySet` follows the key file
    /// that `photos.find` reads (`crate::photos::FileKeyStore`).
    pub async fn get_settings(&self) -> Result<Settings> {
        let settings = self.store().await?.settings().await?;
        Ok(self.with_pexels_key_state(settings))
    }

    /// `settings.update`: Changes the fields present in `patch`.
    pub async fn update_settings(&self, patch: SettingsPatch) -> Result<Settings> {
        let settings = self.store().await?.update_settings(patch).await?;
        Ok(self.with_pexels_key_state(settings))
    }

    /// `settings.setPexelsKey`: Saves (or clears, with `None`) the person's Pexels key. Never returned.
    pub async fn set_pexels_key(&self, key: Option<String>) -> Result<Settings> {
        self.pexels_key_store().save(key.as_deref())?;
        self.get_settings().await
    }

    fn with_pexels_key_state(&self, settings: Settings) -> Settings {
        Settings {
            pexels_key_set: self.pexels_key_set(),
            ..settings
        }
    }

    /// `settings.openExternal`: Opens a link in the person's browser (checkout link, connector setup, Instacart search).
    /// Only http(s) links open (ticket #5: the connector setup and install pages need it).
    pub async fn open_external(&self, url: String) -> Result<()> {
        crate::agent::open_url(&url)
    }
}
