//! Instacart search links: the Store list's one link per Order line, and the link on each line an Order missed.
//! Built with `reqwest::Url` (the `url` crate), so the query is always percent-encoded.

use reqwest::Url;

use crate::types::{Store, StoreSource};

/// The Instacart search page for `query`, at the person's Store when Instacart listed it with a slug (a path
/// segment: `https://www.instacart.com/store/costco/s?k=garlic`), else across Instacart
/// (`https://www.instacart.com/store/s?k=garlic`). Only a lowercase slug is used: Instacart answers 404 for a
/// display name in the path ("Safeway", "CVS®"). The Store list gives Instacart's slug as the id
/// (`crate::agent::instacart_slug`); a Store saved before that still has a name and searches all of Instacart.
pub fn search_url(store: Option<&Store>, query: &str) -> String {
    let mut url = Url::parse("https://www.instacart.com/").expect("a valid base URL");
    {
        let mut path = url.path_segments_mut().expect("an http URL has a path");
        path.push("store");
        if let Some(store) = store.filter(|s| s.source == StoreSource::Instacart && is_slug(&s.id))
        {
            path.push(&store.id);
        }
        path.push("s");
    }
    url.query_pairs_mut().append_pair("k", query.trim());
    url.to_string()
}

/// Where the person reviews and pays when the Agent gave no usable checkout link: the Store's Instacart storefront
/// when Instacart listed it with a slug (`https://www.instacart.com/store/costco/storefront`), else Instacart's home
/// page, where the cart is one click away. Always built here, never taken from the Agent.
pub fn store_url(store: &Store) -> String {
    let mut url = Url::parse("https://www.instacart.com/").expect("a valid base URL");
    if store.source == StoreSource::Instacart && is_slug(&store.id) {
        url.path_segments_mut()
            .expect("an http URL has a path")
            .push("store")
            .push(&store.id)
            .push("storefront");
    }
    url.to_string()
}

fn is_slug(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(id: &str, source: StoreSource) -> Store {
        Store {
            id: id.into(),
            name: "Costco".into(),
            logo_url: None,
            source,
        }
    }

    #[test]
    fn links_are_encoded_and_name_the_store() {
        assert_eq!(
            search_url(
                Some(&store("costco", StoreSource::Instacart)),
                "french's dijon mustard"
            ),
            "https://www.instacart.com/store/costco/s?k=french%27s+dijon+mustard"
        );
        assert_eq!(
            search_url(None, "red bell pepper"),
            "https://www.instacart.com/store/s?k=red+bell+pepper"
        );
        // A typed Store isn't an Instacart slug: search all of Instacart.
        assert_eq!(
            search_url(Some(&store("my-corner-shop", StoreSource::Typed)), "eggs"),
            "https://www.instacart.com/store/s?k=eggs"
        );
        // A display name or anything else that isn't a slug searches all of Instacart (a name in the path is a 404).
        for id in ["Safeway", "CVS®", "a/b?c", "", "-x"] {
            assert_eq!(
                search_url(Some(&store(id, StoreSource::Instacart)), "x&y"),
                "https://www.instacart.com/store/s?k=x%26y",
                "{id}"
            );
        }
    }

    #[test]
    fn the_store_link_is_its_storefront_or_instacart_home() {
        assert_eq!(
            store_url(&store("costco", StoreSource::Instacart)),
            "https://www.instacart.com/store/costco/storefront"
        );
        assert_eq!(
            store_url(&store("my-corner-shop", StoreSource::Typed)),
            "https://www.instacart.com/"
        );
        for id in ["Safeway", "CVS®", "a/b?c", "", "-x"] {
            assert_eq!(
                store_url(&store(id, StoreSource::Instacart)),
                "https://www.instacart.com/",
                "{id}"
            );
        }
    }
}
