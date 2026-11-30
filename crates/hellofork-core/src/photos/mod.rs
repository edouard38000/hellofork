//! Dish photos: thin clients for Pexels (the person's own free key) and Openverse (no key), and the pick of the
//! best landscape photo with its credit. `photos.find` (in `api/photos.rs`) is the only caller.
//!
//! No maintained Rust client exists for either API (docs/research/prior-art.md §7), so each is one request and a
//! few serde structs.

mod key;
mod openverse;
mod pexels;

pub use key::{FileKeyStore, PexelsKeyStore};

use std::sync::OnceLock;
use std::time::Duration;

use crate::error::{CoreError, ErrorCode, Result};
use crate::types::Photo;

pub const PEXELS_BASE: &str = "https://api.pexels.com";
pub const OPENVERSE_BASE: &str = "https://api.openverse.org";

/// Sent to both APIs (Openverse asks clients to name themselves). Names the app only, never the person.
const USER_AGENT: &str = concat!("HelloFork/", env!("CARGO_PKG_VERSION"));

/// A photo is "landscape" when it is at least this much wider than tall.
const MIN_ASPECT: f64 = 1.2;
/// A landscape photo at least this wide beats a smaller one: recipe heroes span the screen.
const GOOD_WIDTH: u32 = 1000;

/// Talks to Pexels and Openverse. The base URLs are fields so the tests can point it at a local server.
#[derive(Debug, Clone)]
pub struct PhotoClient {
    http: reqwest::Client,
    pexels_base: String,
    openverse_base: String,
}

impl PhotoClient {
    pub fn new(pexels_base: impl Into<String>, openverse_base: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .build()
            .expect("reqwest client builds");
        Self {
            http,
            pexels_base: pexels_base.into(),
            openverse_base: openverse_base.into(),
        }
    }

    /// The one client the app uses (real Pexels and Openverse), built on first use.
    pub fn shared() -> &'static PhotoClient {
        static CLIENT: OnceLock<PhotoClient> = OnceLock::new();
        CLIENT.get_or_init(|| PhotoClient::new(PEXELS_BASE, OPENVERSE_BASE))
    }

    /// The best landscape photo for `query`: Pexels when the person saved a key, else Openverse. Pexels with
    /// no usable result (or failing) falls back to Openverse, so a card still gets a photo.
    pub async fn find(&self, query: &str, pexels_key: Option<&str>) -> Result<Option<Photo>> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(None);
        }
        if let Some(key) = pexels_key.map(str::trim).filter(|k| !k.is_empty())
            && let Ok(Some(photo)) = pexels::find(&self.http, &self.pexels_base, key, query).await
        {
            return Ok(Some(photo));
        }
        self.find_openverse(query).await
    }

    /// Pexels only (no fallback), for the live check in `examples/photo_contact_sheet.rs`.
    pub async fn find_pexels(&self, query: &str, key: &str) -> Result<Option<Photo>> {
        pexels::find(&self.http, &self.pexels_base, key, query).await
    }

    /// Openverse only. Openverse matches every word of the query, so a card's 4-5 word phrase ("lemon cod fillet
    /// potatoes") often finds nothing: then the last word is dropped and the search runs again, down to two words
    /// ("lemon cod"). An error on a shorter try keeps the earlier answer (none).
    pub async fn find_openverse(&self, query: &str) -> Result<Option<Photo>> {
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut n = words.len();
        loop {
            let tried = words[..n].join(" ");
            match openverse::find(&self.http, &self.openverse_base, &tried).await {
                Ok(Some(photo)) => return Ok(Some(photo)),
                Ok(None) if n > 2 => n -= 1,
                Ok(None) => return Ok(None),
                Err(e) if n == words.len() => return Err(e),
                Err(_) => return Ok(None),
            }
        }
    }
}

/// The candidate to keep: the first landscape photo at least [`GOOD_WIDTH`] wide, else the first landscape one,
/// else the first whose size the service didn't give. Results keep the service's relevance order.
fn pick_best<T>(items: Vec<T>, size: impl Fn(&T) -> (Option<u32>, Option<u32>)) -> Option<T> {
    let rank = |item: &T| match size(item) {
        (Some(w), Some(h)) if h > 0 && f64::from(w) / f64::from(h) >= MIN_ASPECT => {
            Some(if w >= GOOD_WIDTH { 0 } else { 1 })
        }
        (Some(_), Some(_)) => None, // portrait or square: never a recipe hero
        _ => Some(2),
    };
    // `min_by_key` keeps the first of equal ranks, so the service's order breaks ties.
    items
        .into_iter()
        .filter_map(|item| rank(&item).map(|r| (r, item)))
        .min_by_key(|(r, _)| *r)
        .map(|(_, item)| item)
}

fn upstream(service: &str, e: impl std::fmt::Display) -> CoreError {
    CoreError::new(ErrorCode::Upstream, format!("{service}: {e}"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::types::PhotoSource;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    pub(crate) const PEXELS: &str = include_str!("../../tests/fixtures/photos/pexels_search.json");
    const PEXELS_EMPTY: &str = include_str!("../../tests/fixtures/photos/pexels_empty.json");
    pub(crate) const OPENVERSE: &str =
        include_str!("../../tests/fixtures/photos/openverse_search.json");

    /// A one-route-per-prefix HTTP server on localhost that answers each request with a recorded body and
    /// remembers the request line and headers, so the tests check what was sent without any network.
    pub(crate) struct Mock {
        pub(crate) base: String,
        pub(crate) seen: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    }

    pub(crate) async fn mock(routes: Vec<(&'static str, u16, &'static str)>) -> Mock {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    return;
                };
                // GET requests have no body: read until the blank line that ends the head.
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match sock.read(&mut chunk).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => buf.extend_from_slice(&chunk[..n]),
                    }
                }
                let req = String::from_utf8_lossy(&buf).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                log.lock().unwrap().push(req);
                let (status, body) = routes
                    .iter()
                    .find(|(prefix, _, _)| path.starts_with(prefix))
                    .map(|(_, s, b)| (*s, *b))
                    .unwrap_or((404, "{}"));
                let resp = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });
        Mock { base, seen }
    }

    #[tokio::test]
    async fn with_a_key_pexels_answers_with_its_best_landscape_photo_and_credit() {
        let m = mock(vec![
            ("/v1/search", 200, PEXELS),
            ("/v1/images", 200, OPENVERSE),
        ])
        .await;
        let client = PhotoClient::new(&m.base, &m.base);
        let photo = client
            .find("chicken tacos", Some("k3y"))
            .await
            .unwrap()
            .unwrap();

        // The first result is portrait; the landscape one is picked.
        assert_eq!(photo.source, PhotoSource::Pexels);
        assert_eq!(
            photo.url.as_deref(),
            Some(
                "https://images.pexels.com/photos/4958641/pexels-photo-4958641.jpeg?auto=compress&cs=tinysrgb&dpr=2&h=650&w=940"
            )
        );
        assert_eq!(photo.file, None);
        assert_eq!((photo.width, photo.height), (Some(5472), Some(3648)));
        assert_eq!(photo.credit, "Photo by Los Muertos Crew on Pexels");
        assert_eq!(
            photo.credit_url.as_deref(),
            Some("https://www.pexels.com/@cristian-rojas")
        );
        assert_eq!(
            photo.source_url.as_deref(),
            Some("https://www.pexels.com/photo/chicken-tacos-with-lime-4958641/")
        );
        assert_eq!(photo.license.as_deref(), Some("Pexels License"));

        let seen = m.seen.lock().unwrap();
        assert_eq!(seen.len(), 1, "Openverse is not asked when Pexels answers");
        let req = seen[0].to_lowercase();
        assert!(req.starts_with("get /v1/search?"), "{req}");
        assert!(req.contains("query=chicken+tacos"), "{req}");
        assert!(req.contains("orientation=landscape"), "{req}");
        assert!(
            req.contains("\r\nauthorization: k3y\r\n"),
            "the key goes bare in Authorization: {req}"
        );
    }

    #[tokio::test]
    async fn without_a_key_openverse_answers_and_never_sees_a_key() {
        let m = mock(vec![
            ("/v1/search", 200, PEXELS),
            ("/v1/images", 200, OPENVERSE),
        ])
        .await;
        let client = PhotoClient::new(&m.base, &m.base);
        for key in [None, Some(""), Some("   ")] {
            let photo = client.find("chicken tacos", key).await.unwrap().unwrap();
            // The first result is too small (640 wide); the 1024-wide one wins.
            assert_eq!(photo.source, PhotoSource::Openverse);
            assert_eq!(
                photo.url.as_deref(),
                Some("https://live.staticflickr.com/7420/9876543210_0f1e2d3c4b_b.jpg")
            );
            assert_eq!((photo.width, photo.height), (Some(1024), Some(683)));
            assert_eq!(photo.credit, "“Chicken Tacos” by Jeffreyw, CC BY-SA 2.0");
            assert_eq!(
                photo.credit_url.as_deref(),
                Some("https://www.flickr.com/photos/87654321@N05")
            );
            assert_eq!(
                photo.source_url.as_deref(),
                Some("https://www.flickr.com/photos/87654321@N05/9876543210")
            );
            assert_eq!(photo.license.as_deref(), Some("CC BY-SA 2.0"));
        }
        let seen = m.seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        for req in seen.iter() {
            let req = req.to_lowercase();
            assert!(req.starts_with("get /v1/images/?"), "{req}");
            assert!(req.contains("q=chicken+tacos"), "{req}");
            assert!(req.contains("aspect_ratio=wide"), "{req}");
            assert!(!req.contains("authorization:"), "{req}");
        }
    }

    #[tokio::test]
    async fn openverse_drops_the_last_words_until_a_search_finds_a_photo() {
        let m = mock(vec![
            (
                "/v1/images/?q=lemon+cod+fillet+potatoes&",
                200,
                "{\"results\":[]}",
            ),
            ("/v1/images/?q=lemon+cod+fillet&", 200, "{\"results\":[]}"),
            ("/v1/images", 200, OPENVERSE),
        ])
        .await;
        let client = PhotoClient::new(&m.base, &m.base);
        let photo = client
            .find("lemon cod fillet potatoes", None)
            .await
            .unwrap();
        assert_eq!(photo.unwrap().source, PhotoSource::Openverse);
        let seen = m.seen.lock().unwrap();
        let queries: Vec<&str> = seen
            .iter()
            .map(|r| r.split("q=").nth(1).unwrap().split('&').next().unwrap())
            .collect();
        assert_eq!(
            queries,
            ["lemon+cod+fillet+potatoes", "lemon+cod+fillet", "lemon+cod"]
        );
    }

    #[tokio::test]
    async fn openverse_stops_at_two_words() {
        let m = mock(vec![("/v1/images", 200, "{\"results\":[]}")]).await;
        let client = PhotoClient::new(&m.base, &m.base);
        assert_eq!(
            client.find("halloumi couscous bowl", None).await.unwrap(),
            None
        );
        assert_eq!(m.seen.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn pexels_with_nothing_or_a_bad_key_falls_back_to_openverse() {
        for (status, body) in [(200, PEXELS_EMPTY), (401, "{\"error\":\"bad key\"}")] {
            let m = mock(vec![
                ("/v1/search", status, body),
                ("/v1/images", 200, OPENVERSE),
            ])
            .await;
            let client = PhotoClient::new(&m.base, &m.base);
            let photo = client
                .find("chicken tacos", Some("k3y"))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(photo.source, PhotoSource::Openverse);
            assert_eq!(m.seen.lock().unwrap().len(), 2);
        }
    }

    #[tokio::test]
    async fn nothing_found_is_none_and_a_failing_openverse_is_an_upstream_error() {
        let m = mock(vec![(
            "/v1/images",
            200,
            include_str!("../../tests/fixtures/photos/openverse_empty.json"),
        )])
        .await;
        let client = PhotoClient::new(&m.base, &m.base);
        assert_eq!(client.find("zzzz", None).await.unwrap(), None);
        assert_eq!(client.find("   ", None).await.unwrap(), None);

        let m = mock(vec![("/v1/images", 503, "{}")]).await;
        let client = PhotoClient::new(&m.base, &m.base);
        let err = client.find("tacos", None).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Upstream);
    }

    #[test]
    fn pick_best_prefers_big_landscape_then_landscape_then_unknown_and_never_portrait() {
        let size = |s: &(Option<u32>, Option<u32>)| *s;
        let portrait = (Some(800), Some(1200));
        let small = (Some(640), Some(480));
        let big = (Some(2000), Some(1300));
        let unknown = (None, None);
        assert_eq!(pick_best(vec![portrait, small, big], size), Some(big));
        assert_eq!(pick_best(vec![unknown, portrait, small], size), Some(small));
        assert_eq!(pick_best(vec![portrait, unknown], size), Some(unknown));
        assert_eq!(
            pick_best(vec![portrait, (Some(1000), Some(1000))], size),
            None
        );
    }
}
