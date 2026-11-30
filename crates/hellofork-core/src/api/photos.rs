//! Photos service: a dish photo for a search phrase, Pexels with the person's key, else Openverse.
//! Owner: ticket #6. The clients and the pick live in `crate::photos`.

use super::Core;
use crate::error::Result;
use crate::photos::{FileKeyStore, PexelsKeyStore, PhotoClient};
use crate::types::*;

impl Core {
    /// `photos.find`: The best landscape photo for `query`, with credit and source, or `None`.
    pub async fn find_photo(&self, query: String) -> Result<Option<Photo>> {
        self.find_photo_with(PhotoClient::shared(), &query).await
    }

    /// `find_photo` with a given client (tests point it at a local server). An unreadable key file means
    /// Openverse, not an error.
    async fn find_photo_with(&self, client: &PhotoClient, query: &str) -> Result<Option<Photo>> {
        let key = self.pexels_key_store().load().ok().flatten();
        client.find(query, key.as_deref()).await
    }

    /// Whether the person saved a Pexels key. `settings.get` reports it as `Settings::pexels_key_set`.
    pub fn pexels_key_set(&self) -> bool {
        matches!(self.pexels_key_store().load(), Ok(Some(_)))
    }

    /// Where the Pexels key is kept (a private file in the data folder; see `crate::photos::PexelsKeyStore`).
    pub(crate) fn pexels_key_store(&self) -> impl PexelsKeyStore {
        FileKeyStore::in_data_dir(&self.config().data_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CoreConfig;

    fn fresh_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hellofork-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    #[tokio::test]
    async fn the_saved_key_sends_photos_find_to_pexels() {
        use crate::photos::tests::{OPENVERSE, PEXELS, mock};
        let dir = fresh_dir("photos-wiring");
        let core = Core::new(CoreConfig {
            data_dir: dir.clone(),
        });
        let m = mock(vec![
            ("/v1/search", 200, PEXELS),
            ("/v1/images", 200, OPENVERSE),
        ])
        .await;
        let client = PhotoClient::new(&m.base, &m.base);

        let photo = core
            .find_photo_with(&client, "tacos")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(photo.source, PhotoSource::Openverse);

        core.set_pexels_key(Some("k3y".into())).await.unwrap();
        let photo = core
            .find_photo_with(&client, "tacos")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(photo.source, PhotoSource::Pexels);
        assert!(
            m.seen.lock().unwrap()[1]
                .to_lowercase()
                .contains("\r\nauthorization: k3y\r\n")
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn the_pexels_key_goes_in_and_only_its_presence_comes_back() {
        let dir = fresh_dir("photos-api");
        let core = Core::new(CoreConfig {
            data_dir: dir.clone(),
        });
        assert!(!core.pexels_key_set());

        let settings = core
            .set_pexels_key(Some("secret-key".into()))
            .await
            .unwrap();
        assert!(settings.pexels_key_set);
        assert!(
            !serde_json::to_string(&settings)
                .unwrap()
                .contains("secret-key")
        );
        assert!(core.pexels_key_set());

        let settings = core.set_pexels_key(None).await.unwrap();
        assert!(!settings.pexels_key_set);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn an_empty_query_finds_nothing_without_a_request() {
        let dir = fresh_dir("photos-q");
        let core = Core::new(CoreConfig { data_dir: dir });
        assert_eq!(core.find_photo("  ".into()).await.unwrap(), None);
    }
}
