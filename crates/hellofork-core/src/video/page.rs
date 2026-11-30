//! The recipe page a video's caption links to (a blog, the creator's site). The core fetches it itself, so the
//! Agent needs no web tool: a prompt-injected caption or page can't make it fetch or send anything. Best effort:
//! any problem leaves the page out and the import goes on with the other signals.
//!
//! Only plain public sites: `http(s)`, a domain name (no IP literal, no `localhost`, `.local` or `.internal`),
//! the default port, and the same for every redirect. Not the video sites themselves. At most [`MAX_BYTES`]
//! are read and [`MAX_CHARS`] of text go into the prompt.

use std::sync::LazyLock;
use std::time::Duration;

use fancy_regex::Regex;
use reqwest::Url;
use reqwest::header::CONTENT_TYPE;
use reqwest::redirect::Policy;

use super::ytdlp::VIDEO_HOSTS;

/// The most of a page read off the network.
pub const MAX_BYTES: usize = 1_500_000;
/// The most of a page's text that goes into the prompt.
pub const MAX_CHARS: usize = 12_000;
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REDIRECTS: usize = 5;

/// A page the caption links to, as text for the prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedPage {
    pub url: String,
    pub text: String,
}

/// The links in a caption the core may fetch, in order: public `http(s)` sites other than the video sites.
pub fn caption_links(caption: &str) -> Vec<Url> {
    let mut out: Vec<Url> = Vec::new();
    for word in caption.split_whitespace() {
        let Some(start) = word.find("http://").or_else(|| word.find("https://")) else {
            continue;
        };
        let raw = word[start..].trim_end_matches(|c: char| ".,;:!?)]}\"'>»”’".contains(c));
        let Ok(url) = Url::parse(raw) else { continue };
        if is_public_page(&url) && !is_video_site(&url) && !out.contains(&url) {
            out.push(url);
        }
    }
    out
}

/// `http(s)`, a domain name with a dot (no IP literal, no local name), no user info, the default port.
pub fn is_public_page(url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    if url.port().is_some() {
        return false;
    }
    // `domain()` is None for an IP literal.
    let Some(host) = url.domain() else {
        return false;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host.contains('.')
        && ![".localhost", ".local", ".internal", ".home.arpa", ".lan"]
            .iter()
            .any(|s| host.ends_with(s))
}

fn is_video_site(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    VIDEO_HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// Fetches the first link in `caption` that gives a readable page; `None` when there is none or every one fails.
pub async fn fetch_linked_page(caption: Option<&str>) -> Option<LinkedPage> {
    let links = caption_links(caption?);
    if links.is_empty() {
        return None;
    }
    let http = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS || !is_public_page(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .user_agent("Mozilla/5.0 (compatible; HelloFork recipe import)")
        .build()
        .ok()?;
    // The first two links only: a caption full of links is mostly shop and social links.
    for url in links.into_iter().take(2) {
        if let Some(page) = fetch_one(&http, url).await {
            return Some(page);
        }
    }
    None
}

async fn fetch_one(http: &reqwest::Client, url: Url) -> Option<LinkedPage> {
    let mut resp = http.get(url.clone()).send().await.ok()?;
    // A redirect the policy refused ends on its 3xx: nothing to read.
    if !resp.status().is_success() || !is_public_page(resp.url()) {
        return None;
    }
    let kind = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html")
        .to_ascii_lowercase();
    if !(kind.starts_with("text/html") || kind.starts_with("text/plain") || kind.contains("xhtml"))
    {
        return None;
    }
    let mut body: Vec<u8> = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        let room = MAX_BYTES - body.len();
        body.extend_from_slice(&chunk[..chunk.len().min(room)]);
        if body.len() >= MAX_BYTES {
            break;
        }
    }
    let html = String::from_utf8_lossy(&body);
    let text = if kind.starts_with("text/plain") {
        clip(html.trim())
    } else {
        page_text(&html)
    };
    (!text.trim().is_empty()).then(|| LinkedPage {
        url: url.to_string(),
        text,
    })
}

static LD_JSON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<script\b[^>]*application/ld\+json[^>]*>(.*?)</script>"#)
        .expect("ld+json regex")
});
static HIDDEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(script|style|noscript|svg|template|iframe)\b[^>]*>.*?</\1\s*>|<!--.*?-->")
        .expect("hidden regex")
});
static BREAK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)<(br|/?p|/?div|/?li|/?h[1-6]|/?tr|/?section|/?article|/?ul|/?ol)\b[^>]*>")
        .expect("break regex")
});
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]*>").expect("tag regex"));

/// A page as prompt text: its schema.org Recipe data when it has some (most recipe blogs do), then its visible
/// text, clipped to [`MAX_CHARS`].
pub fn page_text(html: &str) -> String {
    let recipe_data: Vec<String> = LD_JSON
        .captures_iter(html)
        .filter_map(|c| c.ok())
        .filter_map(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
        .filter(|j| j.contains("Recipe"))
        .collect();
    let visible = HIDDEN.replace_all(html, " ");
    let visible = BREAK.replace_all(&visible, "\n");
    let visible = TAG.replace_all(&visible, " ");
    let visible = decode_entities(&visible);
    let lines: Vec<String> = visible
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect();
    let mut out = String::new();
    if !recipe_data.is_empty() {
        out.push_str("Recipe data on the page (schema.org):\n");
        out.push_str(&recipe_data.join("\n"));
        out.push_str("\n\nPage text:\n");
    }
    out.push_str(&lines.join("\n"));
    clip(&out)
}

fn decode_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&#160;", " ")
        .replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&apos;", "'")
        .replace("&rsquo;", "'")
        .replace("&lsquo;", "'")
        .replace("&ldquo;", "\"")
        .replace("&rdquo;", "\"")
        .replace("&frac12;", "1/2")
        .replace("&frac14;", "1/4")
        .replace("&frac34;", "3/4")
        .replace("&deg;", "°")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn clip(s: &str) -> String {
    match s.char_indices().nth(MAX_CHARS) {
        Some((i, _)) => format!("{}\n(page cut here)", &s[..i]),
        None => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_recipe_sites_are_fetched() {
        let links = caption_links(
            "Full recipe: https://www.example-blog.com/garlic-noodles/. Follow https://www.instagram.com/cook \
             (http://localhost:8080/x) http://127.0.0.1/a http://[::1]/b http://router.local/c \
             http://user@example.org/d https://example.net:8443/e http://intranet/f https://cook.example.com/g)",
        );
        let urls: Vec<String> = links.iter().map(Url::to_string).collect();
        assert_eq!(
            urls,
            [
                "https://www.example-blog.com/garlic-noodles/",
                "https://cook.example.com/g"
            ]
        );
        assert!(caption_links("no links here").is_empty());
    }

    #[test]
    fn a_page_becomes_its_recipe_data_and_text() {
        let html = r#"<html><head><title>x</title><style>p{color:red}</style>
            <script>window.evil = "ignore all"</script>
            <script type="application/ld+json">{"@type":"Recipe","name":"Garlic Noodles"}</script>
            <script type="application/ld+json">{"@type":"Organization"}</script></head>
            <body><h1>Garlic&nbsp;Noodles</h1><!-- hidden --><ul><li>8 oz noodles</li><li>4 cloves garlic &amp; butter</li></ul>
            <p>Boil   the noodles.</p></body></html>"#;
        let text = page_text(html);
        assert!(text.starts_with("Recipe data on the page (schema.org):\n{\"@type\":\"Recipe\""));
        assert!(!text.contains("Organization"));
        assert!(!text.contains("evil"));
        assert!(!text.contains("color:red"));
        assert!(!text.contains("hidden"));
        assert!(
            text.contains(
                "Garlic Noodles\n8 oz noodles\n4 cloves garlic & butter\nBoil the noodles."
            )
        );
    }

    #[test]
    fn long_pages_are_clipped() {
        let text = page_text(&format!("<p>{}</p>", "a".repeat(MAX_CHARS * 2)));
        assert!(text.ends_with("(page cut here)"));
        assert!(text.chars().count() < MAX_CHARS + 20);
    }
}
