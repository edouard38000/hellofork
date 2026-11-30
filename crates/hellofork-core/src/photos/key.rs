//! Where the person's Pexels key is kept. Behind a small trait so the storage ticket (#3) or a later move to the
//! OS keychain (docs/research/prior-art.md §7) swaps the backing store without touching the Photos service.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{CoreError, Result};

pub trait PexelsKeyStore {
    fn load(&self) -> Result<Option<String>>;
    /// Saves the key, or forgets it with `None`.
    fn save(&self, key: Option<&str>) -> Result<()>;
}

/// The key in a file only this user can read: `<data dir>/secrets/pexels-key`.
#[derive(Debug, Clone)]
pub struct FileKeyStore {
    path: PathBuf,
}

impl FileKeyStore {
    pub fn in_data_dir(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("secrets").join("pexels-key"),
        }
    }

    /// The same private file store at another path (the Phone companion's pairing token).
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }
}

impl PexelsKeyStore for FileKeyStore {
    fn load(&self) -> Result<Option<String>> {
        match fs::read_to_string(&self.path) {
            Ok(s) => Ok(Some(s.trim().to_string()).filter(|k| !k.is_empty())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(io_error(e)),
        }
    }

    fn save(&self, key: Option<&str>) -> Result<()> {
        let Some(key) = key.map(str::trim).filter(|k| !k.is_empty()) else {
            return match fs::remove_file(&self.path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_error(e)),
                _ => Ok(()),
            };
        };
        let dir = self.path.parent().expect("key path has a folder");
        create_private_dir(dir).map_err(io_error)?;
        // Write a temp file, then rename: a crash never leaves a half-written key.
        let tmp = self.path.with_extension("tmp");
        write_private(&tmp, key).map_err(io_error)?;
        fs::rename(&tmp, &self.path).map_err(io_error)
    }
}

#[cfg(unix)]
fn create_private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

#[cfg(not(unix))]
fn create_private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

#[cfg(unix)]
fn write_private(path: &Path, key: &str) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    // An existing file keeps its old mode on open; make sure it's private.
    f.set_permissions(fs::Permissions::from_mode(0o600))?;
    f.write_all(key.as_bytes())
}

#[cfg(not(unix))]
fn write_private(path: &Path, key: &str) -> io::Result<()> {
    // On Windows the file sits in the user's own app-data folder, which other users can't read.
    fs::write(path, key)
}

fn io_error(e: io::Error) -> CoreError {
    CoreError::internal(format!("key store: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_loads_and_forgets_the_key() {
        let dir = std::env::temp_dir().join(format!("hellofork-key-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok(); // a crashed earlier run may have left a key
        let store = FileKeyStore::in_data_dir(&dir);
        assert_eq!(store.load().unwrap(), None);
        store.save(Some("  abc123 \n")).unwrap();
        assert_eq!(store.load().unwrap().as_deref(), Some("abc123"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&store.path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        store.save(Some("")).unwrap();
        assert_eq!(store.load().unwrap(), None);
        store.save(None).unwrap(); // forgetting twice is fine
        fs::remove_dir_all(&dir).unwrap();
    }
}
