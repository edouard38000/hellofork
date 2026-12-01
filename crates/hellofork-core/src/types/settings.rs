use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use super::{AgentKind, ReachCheck, Store};

/// A browser yt-dlp may read cookies from (Video import, opt-in).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CookieBrowser {
    Chrome,
    Safari,
    Firefox,
    Edge,
    Brave,
}

/// Everything onboarding and Settings choose, stored locally. The Pexels key itself is never sent back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub agent: Option<AgentKind>,
    pub reach: Option<ReachCheck>,
    pub store: Option<Store>,
    /// Where Instacart delivers (US ZIP code), for the Store list.
    pub postal_code: Option<String>,
    /// A Pexels key is saved (set with `settings.setPexelsKey`).
    pub pexels_key_set: bool,
    /// Opt-in: let yt-dlp read this browser's cookies (Instagram).
    pub cookie_browser: Option<CookieBrowser>,
    /// Pantry items: ingredient names left out of the Order by default (editable).
    pub staples: Vec<String>,
    /// The Pantry staples Settings start with, from the core (read only; "Reset to defaults" saves them).
    pub default_staples: Vec<String>,
    /// Onboarding finished.
    pub onboarded: bool,
}

/// `settings.update`'s argument: only the fields present change. `null` clears a field.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<AgentKind>")]
    pub agent: Option<Option<AgentKind>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<ReachCheck>")]
    pub reach: Option<Option<ReachCheck>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<Store>")]
    pub store: Option<Option<Store>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub postal_code: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<CookieBrowser>")]
    pub cookie_browser: Option<Option<CookieBrowser>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staples: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onboarded: Option<bool>,
}

/// `null` → `Some(None)` (clear the field); a missing field stays `None` (leave it).
fn double_option<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}
