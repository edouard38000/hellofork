//! Pexels: `GET /v1/search` with the person's own key, sent bare in the `Authorization` header
//! (https://www.pexels.com/api/documentation/#photos-search).

use serde::Deserialize;

use super::{pick_best, upstream};
use crate::error::Result;
use crate::types::{Photo, PhotoSource};

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    photos: Vec<PexelsPhoto>,
}

#[derive(Debug, Deserialize)]
struct PexelsPhoto {
    width: Option<u32>,
    height: Option<u32>,
    /// The photo's page on Pexels.
    url: String,
    photographer: String,
    photographer_url: Option<String>,
    src: Sources,
}

#[derive(Debug, Deserialize)]
struct Sources {
    original: String,
    /// 940 px wide at 2x: sharp on a laptop, a fraction of the original's size.
    large2x: Option<String>,
}

pub(super) async fn find(
    http: &reqwest::Client,
    base: &str,
    key: &str,
    query: &str,
) -> Result<Option<Photo>> {
    let mut auth = reqwest::header::HeaderValue::from_str(key)
        .map_err(|_| upstream("Pexels", "the saved key has characters a key can't have"))?;
    auth.set_sensitive(true); // never shown if a request is ever logged
    let resp: SearchResponse = http
        .get(format!("{base}/v1/search"))
        .header(reqwest::header::AUTHORIZATION, auth)
        .query(&[
            ("query", query),
            ("orientation", "landscape"),
            ("per_page", "15"),
        ])
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| upstream("Pexels", e))?
        .json()
        .await
        .map_err(|e| upstream("Pexels", e))?;
    Ok(pick_best(resp.photos, |p| (p.width, p.height)).map(into_photo))
}

fn into_photo(p: PexelsPhoto) -> Photo {
    Photo {
        url: Some(p.src.large2x.unwrap_or(p.src.original)),
        file: None,
        // The original's size: `large2x` is a scaled copy with the same aspect ratio.
        width: p.width,
        height: p.height,
        source: PhotoSource::Pexels,
        credit: format!("Photo by {} on Pexels", p.photographer.trim()),
        credit_url: p.photographer_url,
        source_url: Some(p.url),
        license: Some("Pexels License".into()),
    }
}
