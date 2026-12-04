use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use directories::ProjectDirs;
use sha2::{Digest, Sha256};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

pub const APP_DIR_NAME: &str = "listentomyhomework";
pub const DATA_DIR_ENV: &str = "LISTENTOMYHOMEWORK_DATA_DIR";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppData {
    pub root: PathBuf,
    pub parsed_cache: PathBuf,
    pub audio_cache: PathBuf,
    pub models: PathBuf,
}

impl AppData {
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            parsed_cache: root.join("cache/parsed"),
            audio_cache: root.join("cache/audio"),
            models: root.join("models"),
            root,
        }
    }

    pub fn resolve() -> Option<Self> {
        Self::resolve_with(std::env::var_os(DATA_DIR_ENV))
    }

    pub fn resolve_with(override_path: Option<OsString>) -> Option<Self> {
        match override_path {
            Some(path) => Some(Self::from_root(path)),
            None => {
                ProjectDirs::from("", "", APP_DIR_NAME).map(|dirs| Self::from_root(dirs.data_dir()))
            }
        }
    }

    pub fn ensure(&self) -> io::Result<()> {
        for dir in [
            &self.root,
            &self.parsed_cache,
            &self.audio_cache,
            &self.models,
        ] {
            fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

pub fn content_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_extension(format!("{}.{sequence}.tmp", std::process::id()));
    fs::write(&temporary, bytes)?;

    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ltmh-{label}-{}-{unique}", std::process::id()))
    }

    #[test]
    fn from_root_places_caches_under_root() {
        let root = temp_root("layout");
        let app = AppData::from_root(&root);

        assert_eq!(app.root, root);
        assert_eq!(app.parsed_cache, root.join("cache/parsed"));
        assert_eq!(app.audio_cache, root.join("cache/audio"));
        assert_eq!(app.models, root.join("models"));
    }

    #[test]
    fn ensure_creates_every_directory() {
        let root = temp_root("ensure");
        let app = AppData::from_root(&root);

        app.ensure().unwrap();

        assert!(app.root.is_dir());
        assert!(app.parsed_cache.is_dir());
        assert!(app.audio_cache.is_dir());
        assert!(app.models.is_dir());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn override_wins_over_project_dirs() {
        let root = temp_root("override");
        let app = AppData::resolve_with(Some(root.clone().into_os_string())).unwrap();

        assert_eq!(app.root, root);
    }

    #[test]
    fn content_hash_matches_known_sha256() {
        assert_eq!(
            content_hash(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn content_hash_is_stable_across_calls() {
        let bytes = b"the same bytes";
        assert_eq!(content_hash(bytes), content_hash(bytes));
    }
}
