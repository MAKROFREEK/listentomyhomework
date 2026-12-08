use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::app_data::{AppData, content_hash, write_atomic};
use crate::timing::TimedWord;
use crate::tts::CacheKey;

/// One cached TTS block: the FLAC audio and the word timing that belongs to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedTtsBlock {
    pub audio: Vec<u8>,
    pub timing: Vec<TimedWord>,
}

#[derive(Clone)]
pub struct AudioCache {
    root: PathBuf,
    /// Serializes cache reads with writes so the inference thread and the UI
    /// thread cannot remove each other's in-flight entry.
    lock: Arc<Mutex<()>>,
}

impl AudioCache {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn from_app_data(app_data: &AppData) -> Self {
        Self::new(app_data.audio_cache.clone())
    }

    pub fn read(&self, key: &CacheKey) -> Option<Vec<u8>> {
        let _guard = self.lock();
        self.read_locked(key)
    }

    fn read_locked(&self, key: &CacheKey) -> Option<Vec<u8>> {
        let audio_path = self.audio_path(key);
        let audio = fs::read(&audio_path).ok()?;
        let checksum = fs::read_to_string(self.checksum_path(key)).ok()?;

        if !audio.starts_with(b"fLaC") || content_hash(&audio) != checksum.trim() {
            self.remove_locked(key);
            return None;
        }

        Some(audio)
    }

    pub fn write(&self, key: &CacheKey, audio: &[u8]) -> io::Result<()> {
        let _guard = self.lock();
        self.write_locked(key, audio)
    }

    fn write_locked(&self, key: &CacheKey, audio: &[u8]) -> io::Result<()> {
        if !audio.starts_with(b"fLaC") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "audio cache only stores FLAC blocks",
            ));
        }

        let audio_path = self.audio_path(key);
        let checksum = content_hash(audio);
        write_atomic(&audio_path, audio)?;

        if let Err(error) =
            write_atomic(&self.checksum_path(key), format!("{checksum}\n").as_bytes())
        {
            let _ = fs::remove_file(&audio_path);
            return Err(error);
        }

        Ok(())
    }

    /// Reads a block only when the audio and the timing sidecar both match
    /// their checksums. An incomplete or corrupt pair is removed as a whole.
    pub fn read_block(&self, key: &CacheKey) -> Option<CachedTtsBlock> {
        let _guard = self.lock();
        let audio = self.read_locked(key);
        let timing = self.read_timing_locked(key);

        match (audio, timing) {
            (Some(audio), Some(timing)) => Some(CachedTtsBlock { audio, timing }),
            _ => {
                self.remove_locked(key);
                None
            }
        }
    }

    /// Writes the timing pair first so a crash between the writes leaves
    /// either a complete entry or one that reads as a miss.
    pub fn write_block(
        &self,
        key: &CacheKey,
        audio: &[u8],
        timing: &[TimedWord],
    ) -> io::Result<()> {
        let _guard = self.lock();
        let bytes = serde_json::to_vec(timing).map_err(io::Error::other)?;
        write_atomic(&self.timing_path(key), &bytes)?;
        write_atomic(
            &self.timing_checksum_path(key),
            format!("{}\n", content_hash(&bytes)).as_bytes(),
        )?;

        if let Err(error) = self.write_locked(key, audio) {
            let _ = fs::remove_file(self.timing_path(key));
            let _ = fs::remove_file(self.timing_checksum_path(key));
            return Err(error);
        }

        Ok(())
    }

    pub fn clear(&self) -> io::Result<()> {
        let _guard = self.lock();

        match fs::remove_dir_all(&self.root) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }

        fs::create_dir_all(&self.root)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn read_timing_locked(&self, key: &CacheKey) -> Option<Vec<TimedWord>> {
        let bytes = fs::read(self.timing_path(key)).ok()?;
        let checksum = fs::read_to_string(self.timing_checksum_path(key)).ok()?;
        if content_hash(&bytes) != checksum.trim() {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    }

    fn audio_path(&self, key: &CacheKey) -> PathBuf {
        self.root.join(format!("{}.flac", key.digest()))
    }

    fn checksum_path(&self, key: &CacheKey) -> PathBuf {
        self.root.join(format!("{}.sha256", key.digest()))
    }

    fn timing_path(&self, key: &CacheKey) -> PathBuf {
        self.root.join(format!("{}.timing.json", key.digest()))
    }

    fn timing_checksum_path(&self, key: &CacheKey) -> PathBuf {
        self.root.join(format!("{}.timing.sha256", key.digest()))
    }

    fn remove_locked(&self, key: &CacheKey) {
        let _ = fs::remove_file(self.audio_path(key));
        let _ = fs::remove_file(self.checksum_path(key));
        let _ = fs::remove_file(self.timing_path(key));
        let _ = fs::remove_file(self.timing_checksum_path(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timing::TimedWord;
    use std::time::{SystemTime, UNIX_EPOCH};

    const FLAC: &[u8] = b"fLaC\x00\x00\x00\x22test block";

    fn temp_root(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ltmh-{label}-{}-{unique}", std::process::id()))
    }

    fn key() -> CacheKey {
        CacheKey::new("content", "block text", "af_heart", 100, "")
    }

    #[test]
    fn written_blocks_read_back_and_leave_no_temporary_files() {
        let root = temp_root("audio-roundtrip");
        let cache = AudioCache::new(&root);

        cache.write(&key(), FLAC).unwrap();

        assert_eq!(cache.read(&key()).as_deref(), Some(FLAC));
        let names: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 2);
        assert!(
            names
                .iter()
                .all(|name| !name.to_string_lossy().ends_with(".tmp"))
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn corrupt_audio_is_removed_and_read_misses() {
        let root = temp_root("audio-corrupt");
        let cache = AudioCache::new(&root);
        cache.write(&key(), FLAC).unwrap();
        fs::write(cache.audio_path(&key()), b"fLaC broken").unwrap();

        assert_eq!(cache.read(&key()), None);
        assert!(!cache.audio_path(&key()).exists());
        assert!(!cache.checksum_path(&key()).exists());

        cache.write(&key(), FLAC).unwrap();
        assert_eq!(cache.read(&key()).as_deref(), Some(FLAC));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_checksum_is_a_cache_miss() {
        let root = temp_root("audio-checksum");
        let cache = AudioCache::new(&root);
        cache.write(&key(), FLAC).unwrap();
        fs::remove_file(cache.checksum_path(&key())).unwrap();

        assert_eq!(cache.read(&key()), None);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn non_flac_bytes_are_rejected() {
        let root = temp_root("audio-reject");
        let cache = AudioCache::new(&root);

        let error = cache.write(&key(), b"not flac").unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(!cache.audio_path(&key()).exists());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn clearing_audio_leaves_parsed_text_and_models_intact() {
        let root = temp_root("audio-clear");
        let app_data = AppData::from_root(&root);
        app_data.ensure().unwrap();
        let cache = AudioCache::from_app_data(&app_data);
        cache.write(&key(), FLAC).unwrap();

        let parsed = app_data.parsed_cache.join("content.txt");
        let model = app_data.models.join("model.onnx");
        fs::write(&parsed, "parsed text").unwrap();
        fs::write(&model, "model bytes").unwrap();

        cache.clear().unwrap();

        assert_eq!(fs::read_to_string(&parsed).unwrap(), "parsed text");
        assert_eq!(fs::read_to_string(&model).unwrap(), "model bytes");
        assert!(cache.read(&key()).is_none());
        assert_eq!(fs::read_dir(&app_data.audio_cache).unwrap().count(), 0);

        fs::remove_dir_all(root).unwrap();
    }

    fn timing() -> Vec<TimedWord> {
        vec![
            TimedWord {
                word: "Hello".into(),
                start_sample: 1_200,
                end_sample: 3_600,
                source: 0..5,
            },
            TimedWord {
                word: "world.".into(),
                start_sample: 4_800,
                end_sample: 9_600,
                source: 6..12,
            },
        ]
    }

    #[test]
    fn block_entries_round_trip_audio_and_timing() {
        let root = temp_root("audio-block");
        let cache = AudioCache::new(&root);

        cache.write_block(&key(), FLAC, &timing()).unwrap();
        let entry = cache.read_block(&key()).unwrap();

        assert_eq!(entry.audio, FLAC);
        assert_eq!(entry.timing, timing());
        assert_eq!(cache.read(&key()).as_deref(), Some(FLAC));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_or_corrupt_timing_sidecar_is_a_miss() {
        let root = temp_root("audio-timing");
        let cache = AudioCache::new(&root);
        cache.write_block(&key(), FLAC, &timing()).unwrap();

        fs::remove_file(cache.timing_path(&key())).unwrap();
        assert_eq!(cache.read_block(&key()), None);
        assert!(!cache.audio_path(&key()).exists());

        cache.write_block(&key(), FLAC, &timing()).unwrap();
        fs::write(cache.timing_path(&key()), b"[]").unwrap();
        assert_eq!(cache.read_block(&key()), None);
        assert!(!cache.audio_path(&key()).exists());

        cache.write_block(&key(), FLAC, &timing()).unwrap();
        fs::write(cache.timing_checksum_path(&key()), "not a checksum").unwrap();
        assert_eq!(cache.read_block(&key()), None);
        assert!(!cache.timing_path(&key()).exists());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn audio_and_parsed_entries_use_separate_directories_and_suffixes() {
        let root = temp_root("audio-separate");
        let app_data = AppData::from_root(&root);
        let cache = AudioCache::from_app_data(&app_data);
        cache.write(&key(), FLAC).unwrap();

        let audio = cache.audio_path(&key());
        let parsed = app_data
            .parsed_cache
            .join(format!("{}.txt", key().digest()));

        assert_eq!(audio.parent(), Some(app_data.audio_cache.as_path()));
        assert_eq!(audio.extension().unwrap(), "flac");
        assert!(parsed.starts_with(&app_data.parsed_cache));
        assert_ne!(audio, parsed);
        assert!(!parsed.exists());

        fs::remove_dir_all(root).unwrap();
    }
}
