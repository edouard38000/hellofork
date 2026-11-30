use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Where a dish photo came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PhotoSource {
    Pexels,
    Openverse,
    /// A frame of the imported video (Video import).
    VideoFrame,
}

/// A dish photo with its credit. Exactly one of `url` (a remote image) or `file` (a file in the app's data
/// folder, e.g. a video frame) is set; the front end turns `file` into a loadable URL through its transport.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub url: Option<String>,
    /// Relative to the app's data folder, e.g. "photos/r_7f3a.jpg".
    pub file: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub source: PhotoSource,
    /// "Photo by Jane Doe on Pexels", "“Tacos” by jdoe, CC BY 2.0", "Frame from the video".
    pub credit: String,
    /// The photographer's or the work's page, when there is one.
    pub credit_url: Option<String>,
    /// The page the photo was found on (Pexels/Openverse page, or the video link).
    pub source_url: Option<String>,
    /// "Pexels License", "CC BY 2.0", ...
    pub license: Option<String>,
}
