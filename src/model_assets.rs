use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

use sha2::{Digest, Sha256};

use crate::app_data::{AppData, write_atomic};

pub const MODEL_LICENSE: &str = "Apache-2.0";
pub const MODEL_LICENSE_URL: &str =
    "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/blob/main/LICENSE.txt";

/// A runtime asset pinned to one upstream revision, byte size, and digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asset {
    pub path: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub license: &'static str,
}

pub const MODEL: Asset = Asset {
    path: "kokoro/model.onnx",
    url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/model.onnx",
    size: 325_700_391,
    sha256: "d81c0d8e89a78a3c17da609404dc7917e26d2d0bfc441eb7c32ddb7e0d3a5197",
    license: MODEL_LICENSE,
};

static ASSETS: [Asset; 9] = [
    MODEL,
    Asset {
        path: "kokoro/voices/af_alloy.bin",
        url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/voices/af_alloy.bin",
        size: 522_240,
        sha256: "c4a6b876047fd7fb472edf4ebd63cfac7c3b958a7cae7c106e8f038ca6308c45",
        license: MODEL_LICENSE,
    },
    Asset {
        path: "kokoro/voices/af_heart.bin",
        url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/voices/af_heart.bin",
        size: 522_240,
        sha256: "d583ccff3cdca2f7fae535cb998ac07e9fcb90f09737b9a41fa2734ec44a8f0b",
        license: MODEL_LICENSE,
    },
    Asset {
        path: "kokoro/voices/af_sarah.bin",
        url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/voices/af_sarah.bin",
        size: 522_240,
        sha256: "4409fbc125afabacc615d94db5398d847006a737b0247d6892b7a9a0007a2f0a",
        license: MODEL_LICENSE,
    },
    Asset {
        path: "kokoro/voices/am_eric.bin",
        url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/voices/am_eric.bin",
        size: 522_240,
        sha256: "e8b5be17edd1e3636901ce7598baafe2dc8dd8ff707a0c23bf9e461add7e2832",
        license: MODEL_LICENSE,
    },
    Asset {
        path: "kokoro/voices/am_fenrir.bin",
        url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/voices/am_fenrir.bin",
        size: 522_240,
        sha256: "c27989f741f7ee34d273a39d8a595cc0837d35f5ced9a29b7cc162614616df43",
        license: MODEL_LICENSE,
    },
    Asset {
        path: "kokoro/voices/am_liam.bin",
        url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/voices/am_liam.bin",
        size: 522_240,
        sha256: "52403be32fd047c6a44517cb0bcd6b134f2a18baa73e70ef41651e0eab921ade",
        license: MODEL_LICENSE,
    },
    Asset {
        path: "kokoro/voices/am_michael.bin",
        url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/voices/am_michael.bin",
        size: 522_240,
        sha256: "1d1f21dd8da39c30705cd4c75d039d265e9bc4a2a93ed09bc9e1b1225eb95ba1",
        license: MODEL_LICENSE,
    },
    Asset {
        path: "kokoro/voices/am_onyx.bin",
        url: "https://huggingface.co/richardr1126/Kokoro-82M-OpenReader/resolve/main/onnx/voices/am_onyx.bin",
        size: 522_240,
        sha256: "da5d135b424164916d75a68ffb4c2abce3d7d5ccc82dd1ee6cf447ce286145e6",
        license: MODEL_LICENSE,
    },
];

pub fn assets() -> &'static [Asset] {
    &ASSETS
}

pub fn total_size() -> u64 {
    assets().iter().map(|asset| asset.size).sum()
}

#[derive(Debug)]
pub enum AssetError {
    Io(io::Error),
    Http(String),
    UnexpectedStatus(u16),
    SizeMismatch { expected: u64, actual: u64 },
    DigestMismatch { expected: String, actual: String },
}

impl fmt::Display for AssetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::Http(message) => write!(formatter, "download failed: {message}"),
            Self::UnexpectedStatus(status) => {
                write!(formatter, "download failed with HTTP status {status}")
            }
            Self::SizeMismatch { expected, actual } => write!(
                formatter,
                "downloaded {actual} bytes, expected {expected} bytes"
            ),
            Self::DigestMismatch { expected, actual } => {
                write!(
                    formatter,
                    "SHA-256 mismatch: expected {expected}, got {actual}"
                )
            }
        }
    }
}

impl std::error::Error for AssetError {}

impl From<io::Error> for AssetError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub struct Fetch {
    pub status: u16,
    pub content_length: Option<u64>,
    pub body: Box<dyn Read + Send>,
}

pub trait Transport {
    fn fetch(&self, url: &str, offset: u64) -> Result<Fetch, AssetError>;
}

pub struct HttpTransport;

impl Transport for HttpTransport {
    fn fetch(&self, url: &str, offset: u64) -> Result<Fetch, AssetError> {
        let mut request = ureq::get(url);
        if offset > 0 {
            request = request.header("Range", format!("bytes={offset}-"));
        }

        let response = request
            .call()
            .map_err(|error| AssetError::Http(error.to_string()))?;
        let (parts, body) = response.into_parts();
        let content_length = parts
            .headers
            .get("content-length")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse().ok());

        Ok(Fetch {
            status: parts.status.as_u16(),
            content_length,
            body: Box::new(body.into_reader()),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadProgress {
    pub asset: &'static str,
    pub asset_index: usize,
    pub asset_count: usize,
    pub asset_bytes: u64,
    pub asset_total: u64,
    pub overall_bytes: u64,
    pub overall_total: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobState {
    pub progress: DownloadProgress,
    pub running: bool,
    pub finished: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ModelStore {
    models: PathBuf,
}

impl ModelStore {
    pub fn new(models: impl Into<PathBuf>) -> Self {
        Self {
            models: models.into(),
        }
    }

    pub fn from_app_data(app_data: &AppData) -> Self {
        Self::new(app_data.models.clone())
    }

    pub fn root(&self) -> &Path {
        &self.models
    }

    /// True when every pinned asset file exists. Digests are checked before
    /// use, not here, because hashing several hundred MB on every frame would
    /// stall the UI.
    pub fn present(&self) -> bool {
        assets()
            .iter()
            .all(|asset| self.models.join(asset.path).is_file())
    }

    pub fn missing(&self) -> Vec<&'static Asset> {
        assets()
            .iter()
            .filter(|asset| !self.models.join(asset.path).is_file())
            .collect()
    }

    pub fn verify(&self) -> Result<(), AssetError> {
        for asset in assets() {
            verify_file(&self.models.join(asset.path), asset)?;
        }
        Ok(())
    }

    pub fn download_all(&self) -> Result<(), AssetError> {
        self.download_all_with(&HttpTransport, |_| {})
    }

    pub fn download_all_with(
        &self,
        transport: &dyn Transport,
        mut progress: impl FnMut(DownloadProgress),
    ) -> Result<(), AssetError> {
        fs::create_dir_all(&self.models)?;
        let overall_total = total_size();
        let asset_count = assets().len();
        let mut completed = 0;

        for (asset_index, asset) in assets().iter().enumerate() {
            let base = completed;
            download_asset_with(
                asset,
                &self.models,
                transport,
                |asset_bytes, asset_total| {
                    progress(DownloadProgress {
                        asset: asset.path,
                        asset_index,
                        asset_count,
                        asset_bytes,
                        asset_total,
                        overall_bytes: base + asset_bytes,
                        overall_total,
                    });
                },
            )?;

            completed += asset.size;
            progress(DownloadProgress {
                asset: asset.path,
                asset_index,
                asset_count,
                asset_bytes: asset.size,
                asset_total: asset.size,
                overall_bytes: completed,
                overall_total,
            });
        }

        write_manifest(&self.models)?;
        Ok(())
    }
}

pub fn download_asset_with(
    asset: &Asset,
    models: &Path,
    transport: &dyn Transport,
    mut progress: impl FnMut(u64, u64),
) -> Result<(), AssetError> {
    let destination = models.join(asset.path);
    let part = part_path(&destination);

    if destination.is_file() {
        match verify_file(&destination, asset) {
            Ok(()) => return Ok(()),
            Err(AssetError::DigestMismatch { .. } | AssetError::SizeMismatch { .. }) => {
                fs::remove_file(&destination)?;
            }
            Err(error) => return Err(error),
        }
    }

    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut offset = match fs::metadata(&part) {
        Ok(metadata) => metadata.len(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
        Err(error) => return Err(error.into()),
    };

    if offset > asset.size {
        fs::remove_file(&part)?;
        offset = 0;
    }

    if offset == asset.size {
        if hash_file(&part)? == asset.sha256 {
            fs::rename(&part, &destination)?;
            progress(asset.size, asset.size);
            return Ok(());
        }
        fs::remove_file(&part)?;
        offset = 0;
    }

    let mut response = transport.fetch(asset.url, offset)?;

    if offset > 0 && response.status == 200 {
        // The server ignored the Range request. Start over rather than
        // appending a second copy of the file.
        offset = 0;
    } else if response.status != 200 && response.status != 206 {
        return Err(AssetError::UnexpectedStatus(response.status));
    }

    if let Some(length) = response.content_length {
        let expected = asset.size - offset;
        if length != expected {
            return Err(AssetError::SizeMismatch {
                expected,
                actual: length,
            });
        }
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(offset > 0)
        .truncate(offset == 0)
        .write(true)
        .open(&part)?;

    let mut buffer = [0_u8; 64 * 1024];
    let mut downloaded = offset;
    progress(downloaded, asset.size);

    loop {
        let read = response.body.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        downloaded += read as u64;
        if downloaded > asset.size {
            return Err(AssetError::SizeMismatch {
                expected: asset.size,
                actual: downloaded,
            });
        }
        progress(downloaded, asset.size);
    }

    file.flush()?;
    drop(file);

    if downloaded != asset.size {
        return Err(AssetError::SizeMismatch {
            expected: asset.size,
            actual: downloaded,
        });
    }

    let actual = hash_file(&part)?;
    if actual != asset.sha256 {
        let _ = fs::remove_file(&part);
        return Err(AssetError::DigestMismatch {
            expected: asset.sha256.to_owned(),
            actual,
        });
    }

    fs::rename(&part, &destination)?;
    progress(asset.size, asset.size);
    Ok(())
}

fn part_path(destination: &Path) -> PathBuf {
    let name = destination
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "download".to_owned());
    destination.with_file_name(format!("{name}.part"))
}

fn verify_file(path: &Path, asset: &Asset) -> Result<(), AssetError> {
    let actual = fs::metadata(path)?.len();
    if actual != asset.size {
        return Err(AssetError::SizeMismatch {
            expected: asset.size,
            actual,
        });
    }

    let digest = hash_file(path)?;
    if digest != asset.sha256 {
        return Err(AssetError::DigestMismatch {
            expected: asset.sha256.to_owned(),
            actual: digest,
        });
    }

    Ok(())
}

fn hash_file(path: &Path) -> Result<String, AssetError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];

    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn manifest_text() -> String {
    let mut lines: Vec<_> = assets()
        .iter()
        .map(|asset| format!("{}  {}", asset.sha256, asset.path))
        .collect();
    lines.sort();

    let mut text = String::from("# listentomyhomework assets\n");
    for line in lines {
        text.push_str(&line);
        text.push('\n');
    }
    text
}

pub fn write_manifest(models: &Path) -> Result<(), AssetError> {
    write_atomic(&models.join("assets.sha256"), manifest_text().as_bytes())?;
    Ok(())
}

/// Starts the download on a background thread and exposes progress for the UI.
pub struct DownloadJob {
    state: Arc<Mutex<JobState>>,
}

impl DownloadJob {
    pub fn start(store: ModelStore) -> Self {
        let state = Arc::new(Mutex::new(JobState {
            running: true,
            ..JobState::default()
        }));
        let shared = Arc::clone(&state);

        thread::spawn(move || {
            let result = store.download_all_with(&HttpTransport, |progress| {
                lock(&shared).progress = progress;
            });
            let mut state = lock(&shared);
            state.running = false;
            state.finished = true;
            state.error = result.err().map(|error| error.to_string());
        });

        Self { state }
    }

    pub fn state(&self) -> JobState {
        lock(&self.state).clone()
    }

    pub fn running(&self) -> bool {
        lock(&self.state).running
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    const BODY: &[u8] = b"pinned model bytes";

    fn temp_root(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ltmh-{label}-{}-{unique}", std::process::id()))
    }

    fn test_asset() -> (&'static str, Asset) {
        // The digest must match BODY, so compute it once per test process and
        // leak the string into a static slot. Asset uses &'static str.
        use std::sync::OnceLock;
        static SHA: OnceLock<String> = OnceLock::new();
        let sha = SHA.get_or_init(|| crate::app_data::content_hash(BODY));
        (
            "kokoro/test.bin",
            Asset {
                path: "kokoro/test.bin",
                url: "https://example.invalid/test.bin",
                size: BODY.len() as u64,
                sha256: Box::leak(sha.clone().into_boxed_str()),
                license: MODEL_LICENSE,
            },
        )
    }

    struct FakeTransport {
        body: Vec<u8>,
        status: u16,
        ignore_range: bool,
        announce_length: bool,
        offsets: Mutex<Vec<u64>>,
    }

    impl FakeTransport {
        fn new(body: &[u8]) -> Self {
            Self {
                body: body.to_vec(),
                status: 200,
                ignore_range: false,
                announce_length: true,
                offsets: Mutex::new(Vec::new()),
            }
        }

        fn offsets(&self) -> Vec<u64> {
            self.offsets.lock().unwrap().clone()
        }
    }

    impl Transport for FakeTransport {
        fn fetch(&self, _url: &str, offset: u64) -> Result<Fetch, AssetError> {
            self.offsets.lock().unwrap().push(offset);
            let start = if self.ignore_range {
                0
            } else {
                offset as usize
            };
            let status = if offset > 0 && !self.ignore_range {
                206
            } else {
                self.status
            };
            let body = self.body[start..].to_vec();

            Ok(Fetch {
                status,
                content_length: self.announce_length.then_some(body.len() as u64),
                body: Box::new(Cursor::new(body)),
            })
        }
    }

    #[test]
    fn assets_are_pinned_and_unique() {
        let mut paths = std::collections::HashSet::new();

        for asset in assets() {
            assert_eq!(asset.sha256.len(), 64);
            assert!(asset.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(asset.sha256.chars().all(|c| !c.is_ascii_uppercase()));
            assert!(asset.size > 0);
            assert!(asset.url.starts_with("https://"));
            assert!(
                paths.insert(asset.path),
                "duplicate asset path {}",
                asset.path
            );
        }

        assert_eq!(assets().len(), 9);
        assert_eq!(total_size(), 329_878_311);
    }

    #[test]
    fn voice_urls_are_fully_qualified() {
        for asset in assets() {
            assert_ne!(asset.url, "", "{} has no URL", asset.path);
            assert!(asset.url.ends_with(".onnx") || asset.url.ends_with(".bin"));
        }
    }

    #[test]
    fn download_writes_verified_file_and_reports_progress() {
        let (path, asset) = test_asset();
        let root = temp_root("download");
        let transport = FakeTransport::new(BODY);
        let mut seen = Vec::new();

        download_asset_with(&asset, &root, &transport, |done, total| {
            seen.push((done, total))
        })
        .unwrap();

        assert_eq!(fs::read(root.join(path)).unwrap(), BODY);
        assert_eq!(transport.offsets(), vec![0]);
        assert_eq!(seen.last(), Some(&(BODY.len() as u64, BODY.len() as u64)));
        assert!(!root.join(format!("{path}.part")).exists());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resume_appends_from_partial_file_and_requests_range() {
        let (path, asset) = test_asset();
        let root = temp_root("resume");
        fs::create_dir_all(root.join("kokoro")).unwrap();
        fs::write(root.join(format!("{path}.part")), &BODY[..7]).unwrap();
        let transport = FakeTransport::new(BODY);

        download_asset_with(&asset, &root, &transport, |_, _| {}).unwrap();

        assert_eq!(transport.offsets(), vec![7]);
        assert_eq!(fs::read(root.join(path)).unwrap(), BODY);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn server_ignoring_range_restarts_instead_of_duplicating() {
        let (path, asset) = test_asset();
        let root = temp_root("ignore-range");
        fs::create_dir_all(root.join("kokoro")).unwrap();
        fs::write(root.join(format!("{path}.part")), &BODY[..7]).unwrap();
        let mut transport = FakeTransport::new(BODY);
        transport.ignore_range = true;

        download_asset_with(&asset, &root, &transport, |_, _| {}).unwrap();

        assert_eq!(transport.offsets(), vec![7]);
        assert_eq!(fs::read(root.join(path)).unwrap(), BODY);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn digest_mismatch_removes_partial_file() {
        let (path, asset) = test_asset();
        let root = temp_root("bad-digest");
        let transport = FakeTransport::new(b"abcdefghijklmnopqr");

        let error = download_asset_with(&asset, &root, &transport, |_, _| {}).unwrap_err();

        assert!(matches!(error, AssetError::DigestMismatch { .. }));
        assert!(!root.join(path).exists());
        assert!(!root.join(format!("{path}.part")).exists());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_existing_verified_file_is_not_downloaded_again() {
        let (path, asset) = test_asset();
        let root = temp_root("already");
        fs::create_dir_all(root.join("kokoro")).unwrap();
        fs::write(root.join(path), BODY).unwrap();
        let transport = FakeTransport::new(BODY);

        download_asset_with(&asset, &root, &transport, |_, _| {}).unwrap();

        assert!(transport.offsets().is_empty());
        assert_eq!(fs::read(root.join(path)).unwrap(), BODY);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_existing_corrupt_file_is_replaced() {
        let (path, asset) = test_asset();
        let root = temp_root("corrupt");
        fs::create_dir_all(root.join("kokoro")).unwrap();
        fs::write(root.join(path), b"wrong").unwrap();
        let transport = FakeTransport::new(BODY);

        download_asset_with(&asset, &root, &transport, |_, _| {}).unwrap();

        assert_eq!(transport.offsets(), vec![0]);
        assert_eq!(fs::read(root.join(path)).unwrap(), BODY);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn http_error_status_is_reported_without_creating_a_file() {
        let (path, asset) = test_asset();
        let root = temp_root("http-error");
        let mut transport = FakeTransport::new(BODY);
        transport.status = 503;

        let error = download_asset_with(&asset, &root, &transport, |_, _| {}).unwrap_err();

        assert!(matches!(error, AssetError::UnexpectedStatus(503)));
        assert!(!root.join(path).exists());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn short_body_keeps_partial_file_for_resume() {
        let (path, asset) = test_asset();
        let root = temp_root("short");
        let mut transport = FakeTransport::new(&BODY[..5]);
        transport.announce_length = false;

        let error = download_asset_with(&asset, &root, &transport, |_, _| {}).unwrap_err();

        assert!(matches!(error, AssetError::SizeMismatch { .. }));
        assert!(!root.join(path).exists());
        assert_eq!(
            fs::read(root.join(format!("{path}.part"))).unwrap().len(),
            5
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manifest_lists_every_asset_once() {
        let text = manifest_text();
        for asset in assets() {
            assert!(text.contains(&format!("{}  {}", asset.sha256, asset.path)));
        }
        assert!(text.starts_with("# listentomyhomework assets\n"));
    }

    #[test]
    fn write_manifest_writes_the_pinned_list() {
        let root = temp_root("manifest");
        fs::create_dir_all(&root).unwrap();

        write_manifest(&root).unwrap();

        assert_eq!(
            fs::read_to_string(root.join("assets.sha256")).unwrap(),
            manifest_text()
        );

        fs::remove_dir_all(root).unwrap();
    }
}
