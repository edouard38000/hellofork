//! Openverse: `GET /v1/images/`, anonymous (no key; rate-limited per IP), openly licensed photos
//! (https://api.openverse.org/v1/#tag/images/operation/images_search).

use serde::Deserialize;

use super::{pick_best, upstream};
use crate::error::Result;
use crate::types::{Photo, PhotoSource};

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    results: Vec<Image>,
}

#[derive(Debug, Deserialize)]
struct Image {
    title: Option<String>,
    /// The image file itself.
    url: String,
    /// The page the work lives on (Flickr, Wikimedia Commons...).
    foreign_landing_url: Option<String>,
    creator: Option<String>,
    creator_url: Option<String>,
    /// "by", "by-sa", "cc0", "pdm"...
    license: String,
    license_version: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

pub(super) async fn find(http: &reqwest::Client, base: &str, query: &str) -> Result<Option<Photo>> {
    let resp: SearchResponse = http
        .get(format!("{base}/v1/images/"))
        .query(&[
            ("q", query),
            ("aspect_ratio", "wide"),
            ("category", "photograph"),
            ("mature", "false"),
            ("page_size", "20"),
        ])
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| upstream("Openverse", e))?
        .json()
        .await
        .map_err(|e| upstream("Openverse", e))?;
    Ok(pick_best(resp.results, |i| (i.width, i.height)).map(into_photo))
}

fn into_photo(i: Image) -> Photo {
    let license = license_name(&i.license, i.license_version.as_deref());
    let title = i.title.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let creator = i
        .creator
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    let credit = match (title, creator) {
        (Some(t), Some(c)) => format!("“{t}” by {c}, {license}"),
        (Some(t), None) => format!("“{t}”, {license}"),
        (None, Some(c)) => format!("Photo by {c}, {license}"),
        (None, None) => format!("Photo from Openverse, {license}"),
    };
    Photo {
        url: Some(i.url),
        file: None,
        width: i.width,
        height: i.height,
        source: PhotoSource::Openverse,
        credit,
        credit_url: i.creator_url.or_else(|| i.foreign_landing_url.clone()),
        source_url: i.foreign_landing_url,
        license: Some(license),
    }
}

/// Openverse's licence code as people write it: "by-sa" 2.0 → "CC BY-SA 2.0", "cc0" → "CC0 1.0".
fn license_name(code: &str, version: Option<&str>) -> String {
    let version = version.filter(|v| !v.is_empty() && *v != "N/A");
    let name = match code.to_ascii_lowercase().as_str() {
        "cc0" => "CC0".to_string(),
        "pdm" => return "Public Domain Mark".to_string(),
        other => format!("CC {}", other.to_ascii_uppercase()),
    };
    match version {
        Some(v) => format!("{name} {v}"),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licence_names_read_like_creative_commons_writes_them() {
        assert_eq!(license_name("by", Some("2.0")), "CC BY 2.0");
        assert_eq!(license_name("by-nc-sa", Some("4.0")), "CC BY-NC-SA 4.0");
        assert_eq!(license_name("cc0", Some("1.0")), "CC0 1.0");
        assert_eq!(license_name("pdm", Some("1.0")), "Public Domain Mark");
        assert_eq!(license_name("by", None), "CC BY");
    }

    #[test]
    fn a_work_without_title_or_creator_still_gets_a_credit() {
        let fixture: SearchResponse = serde_json::from_str(include_str!(
            "../../tests/fixtures/photos/openverse_search.json"
        ))
        .unwrap();
        let untitled = fixture.results.into_iter().nth(2).unwrap();
        let photo = into_photo(untitled);
        assert_eq!(photo.credit, "Photo from Openverse, CC0 1.0");
        assert_eq!(photo.credit_url, photo.source_url);
        assert_eq!(
            photo.source_url.as_deref(),
            Some("https://commons.wikimedia.org/w/index.php?curid=101010")
        );
    }
}
