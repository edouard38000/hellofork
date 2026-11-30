//! Settings service: the Agent, reach result, Store, Pexels key, cookie opt-in and Pantry staples, stored
//! locally. Owners: ticket #3 (storage), #5 (Agent, Store), #6 (Pexels key), #12 (cookies).

use super::Core;
use crate::error::{CoreError, ErrorCode, Result};
use crate::photos::PexelsKeyStore;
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
    pub async fn set_pexels_key(&self, key: Option<String>) -> Result<Settings> {
        self.pexels_key_store().save(key.as_deref())?;
        match self.get_settings().await {
            Ok(settings) => Ok(Settings {
                pexels_key_set: self.pexels_key_set(),
                ..settings
            }),
            // Until the storage ticket (#3) fills in `settings.get`, answer with defaults and the key's state.
            Err(e) if e.code == ErrorCode::NotBuiltYet => Ok(Settings {
                agent: None,
                reach: None,
                store: None,
                postal_code: None,
                pexels_key_set: self.pexels_key_set(),
                cookie_browser: None,
                staples: Vec::new(),
                onboarded: false,
            }),
            Err(e) => Err(e),
        }
    }

    /// `settings.openExternal`: Opens a link in the person's browser (checkout link, connector setup, Instacart search).
    pub async fn open_external(&self, _url: String) -> Result<()> {
        Err(CoreError::not_built_yet("settings.openExternal"))
    }
}
