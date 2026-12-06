use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::thread;

use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;

use crate::model_assets::{AssetError, MODEL, ModelStore};

pub const SAMPLE_RATE: u32 = 24_000;
/// One Kokoro duration frame is 600 samples at 24 kHz.
pub const FRAME_SAMPLES: usize = 600;
pub const VOICE_ROWS: usize = 510;
pub const STYLE_DIM: usize = 256;
pub const MAX_TOKENS: usize = 510;
/// Upper bound for a manually configured intra-op thread count.
pub const MAX_INTRA_THREADS: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct SynthesisRequest {
    /// Phoneme ids without the leading and trailing pad tokens.
    pub tokens: Vec<i64>,
    /// One 256-float style row from a Kokoro voice pack.
    pub style: Vec<f32>,
    /// Playback speed multiplier. 1.0 is normal.
    pub speed: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Synthesis {
    pub waveform: Vec<f32>,
    /// Duration frames for every input token, including the two pad tokens.
    pub durations: Vec<i64>,
}

impl Synthesis {
    pub fn samples(&self) -> usize {
        self.waveform.len()
    }

    pub fn seconds(&self) -> f64 {
        self.waveform.len() as f64 / SAMPLE_RATE as f64
    }
}

pub struct KokoroModel {
    session: Session,
    _environment: Environment,
}

impl KokoroModel {
    /// Verifies every pinned asset, then loads the model with the CPU execution
    /// provider. Verification is deliberately before the session builder so a
    /// missing or corrupt asset never reaches ONNX Runtime.
    pub fn load(store: &ModelStore) -> Result<Self, KokoroError> {
        Self::load_with_threads(store, resolve_intra_threads(None))
    }

    /// Loads with an explicit resolved intra-op thread count. The caller owns
    /// precedence between the saved setting and the environment override.
    pub fn load_with_threads(store: &ModelStore, threads: usize) -> Result<Self, KokoroError> {
        store.verify()?;
        if !(1..=MAX_INTRA_THREADS).contains(&threads) {
            return Err(KokoroError::InvalidInput(format!(
                "{threads} intra-op threads is outside 1..={MAX_INTRA_THREADS}"
            )));
        }

        let environment = environment()?;
        let session = Session::builder(&environment)?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .with_intra_threads(threads)?
            .commit_from_file(store.root().join(MODEL.path))?;

        Ok(Self {
            session,
            _environment: environment,
        })
    }

    pub fn synthesize(&mut self, request: &SynthesisRequest) -> Result<Synthesis, KokoroError> {
        validate(request)?;

        let mut input_ids = Vec::with_capacity(request.tokens.len() + 2);
        input_ids.push(0_i64);
        input_ids.extend_from_slice(&request.tokens);
        input_ids.push(0_i64);

        let input_ids = Tensor::from_array((
            [1_i64, input_ids.len() as i64],
            input_ids.into_boxed_slice(),
        ))?;
        let style = Tensor::from_array((
            [1_i64, STYLE_DIM as i64],
            request.style.clone().into_boxed_slice(),
        ))?;
        let speed = Tensor::from_array(([1_i64], vec![request.speed].into_boxed_slice()))?;

        let outputs = self.session.run(ort::inputs![
            "input_ids" => input_ids,
            "style" => style,
            "speed" => speed,
        ])?;

        let (_, waveform) = outputs["waveform"].try_extract_tensor::<f32>()?;
        let (_, durations) = outputs["duration"].try_extract_tensor::<i64>()?;
        let waveform = waveform.to_vec();
        let durations = durations.to_vec();

        if waveform.is_empty() {
            return Err(KokoroError::InvalidOutput("waveform is empty".to_owned()));
        }
        if durations.len() != input_ids_len(request) {
            return Err(KokoroError::InvalidOutput(format!(
                "duration has {} values for {} tokens",
                durations.len(),
                input_ids_len(request)
            )));
        }
        let frames: i64 = durations.iter().sum();
        if frames < 0 || waveform.len() != frames as usize * FRAME_SAMPLES {
            return Err(KokoroError::InvalidOutput(format!(
                "waveform has {} samples for {frames} frames",
                waveform.len()
            )));
        }

        Ok(Synthesis {
            waveform,
            durations,
        })
    }
}

/// Reads one 256-float row from a raw little-endian Kokoro voice pack.
pub fn load_voice_row(path: &Path, row: usize) -> Result<Vec<f32>, KokoroError> {
    let bytes = fs::read(path)?;
    let expected = VOICE_ROWS * STYLE_DIM * size_of::<f32>();
    if bytes.len() != expected {
        return Err(KokoroError::InvalidInput(format!(
            "{} has {} bytes, expected {expected}",
            path.display(),
            bytes.len()
        )));
    }
    if row >= VOICE_ROWS {
        return Err(KokoroError::InvalidInput(format!(
            "voice row {row} is outside 0..{VOICE_ROWS}"
        )));
    }

    let start = row * STYLE_DIM * size_of::<f32>();
    let style = bytes[start..start + STYLE_DIM * size_of::<f32>()]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect();

    Ok(style)
}

fn validate(request: &SynthesisRequest) -> Result<(), KokoroError> {
    if request.tokens.is_empty() {
        return Err(KokoroError::InvalidInput("no phoneme tokens".to_owned()));
    }
    if request.tokens.len() > MAX_TOKENS {
        return Err(KokoroError::InvalidInput(format!(
            "{} tokens exceeds the {MAX_TOKENS}-token limit",
            request.tokens.len()
        )));
    }
    if request.style.len() != STYLE_DIM {
        return Err(KokoroError::InvalidInput(format!(
            "style has {} values, expected {STYLE_DIM}",
            request.style.len()
        )));
    }
    if !request.speed.is_finite() || request.speed <= 0.0 {
        return Err(KokoroError::InvalidInput(format!(
            "speed {} is not positive and finite",
            request.speed
        )));
    }
    Ok(())
}

fn input_ids_len(request: &SynthesisRequest) -> usize {
    request.tokens.len() + 2
}

fn environment() -> Result<Environment, KokoroError> {
    static ENVIRONMENT: OnceLock<Environment> = OnceLock::new();
    static INIT: Mutex<()> = Mutex::new(());

    if let Some(environment) = ENVIRONMENT.get() {
        return Ok(environment.clone());
    }

    let _guard = INIT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(environment) = ENVIRONMENT.get() {
        return Ok(environment.clone());
    }

    let environment = ort::init().build()?;
    let _ = ENVIRONMENT.set(environment.clone());
    Ok(environment)
}

/// Saves-thread precedence: `LISTENTOMYHOMEWORK_THREADS`, then a configured
/// value from settings, then the physical-core default. Invalid values fall
/// through instead of failing model load.
pub fn resolve_intra_threads(configured: Option<usize>) -> usize {
    env_intra_threads()
        .or(configured)
        .map_or_else(default_intra_threads, |threads| {
            threads.clamp(1, MAX_INTRA_THREADS)
        })
}

/// Physical cores minus one, never below one. No static cap: the default
/// scales with the machine. Manual overrides still clamp to
/// [`MAX_INTRA_THREADS`].
pub fn default_intra_threads() -> usize {
    default_threads_for(physical_cores())
}

/// The usable intra-op pool for a machine with `physical_cores` real cores.
/// One core is reserved for the UI and audio thread.
pub fn default_threads_for(physical_cores: usize) -> usize {
    physical_cores.saturating_sub(1).max(1)
}

fn env_intra_threads() -> Option<usize> {
    let value = std::env::var("LISTENTOMYHOMEWORK_THREADS").ok()?;
    let threads = value.parse().ok()?;
    (threads > 0).then_some(threads)
}

fn physical_cores() -> usize {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .map(|cpuinfo| physical_cores_in(&cpuinfo))
        .filter(|&cores| cores > 0)
        .unwrap_or_else(logical_cores)
}

/// Counts unique `(physical id, core id)` pairs in Linux `/proc/cpuinfo`.
/// Falls back to the reported `cpu cores` value, then to zero so the caller
/// can use the logical core count.
fn physical_cores_in(cpuinfo: &str) -> usize {
    let mut cores = HashSet::new();
    let mut package = None;
    let mut core = None;
    let mut reported = 0;

    let mut finish = |package: Option<usize>, core: Option<usize>| {
        if let (Some(package), Some(core)) = (package, core) {
            cores.insert((package, core));
        }
    };

    for line in cpuinfo.lines() {
        if line.trim().is_empty() {
            finish(package.take(), core.take());
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key.trim() {
            "physical id" => package = value.trim().parse().ok(),
            "core id" => core = value.trim().parse().ok(),
            "cpu cores" => {
                reported = reported.max(value.trim().parse().unwrap_or(0));
            }
            _ => {}
        }
    }
    finish(package, core);

    if !cores.is_empty() {
        cores.len()
    } else {
        reported
    }
}

fn logical_cores() -> usize {
    thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1)
}

#[derive(Debug)]
pub enum KokoroError {
    Assets(AssetError),
    Io(std::io::Error),
    Ort(String),
    InvalidInput(String),
    InvalidOutput(String),
}

impl fmt::Display for KokoroError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Assets(error) => write!(formatter, "{error}"),
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::Ort(error) => write!(formatter, "ONNX Runtime error: {error}"),
            Self::InvalidInput(message) => write!(formatter, "invalid synthesis input: {message}"),
            Self::InvalidOutput(message) => {
                write!(formatter, "invalid synthesis output: {message}")
            }
        }
    }
}

impl std::error::Error for KokoroError {}

impl From<AssetError> for KokoroError {
    fn from(error: AssetError) -> Self {
        Self::Assets(error)
    }
}

impl From<std::io::Error> for KokoroError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl<R> From<ort::Error<R>> for KokoroError {
    fn from(error: ort::Error<R>) -> Self {
        Self::Ort(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ltmh-{label}-{}-{unique}", std::process::id()))
    }

    fn request() -> SynthesisRequest {
        SynthesisRequest {
            tokens: vec![50, 157, 43],
            style: vec![0.0; STYLE_DIM],
            speed: 1.0,
        }
    }

    #[test]
    fn input_ids_are_padded_with_sentinels() {
        assert_eq!(input_ids_len(&request()), 5);
    }

    #[test]
    fn validation_rejects_empty_tokens() {
        let mut request = request();
        request.tokens.clear();
        assert!(matches!(
            validate(&request),
            Err(KokoroError::InvalidInput(_))
        ));
    }

    #[test]
    fn validation_rejects_too_many_tokens() {
        let mut request = request();
        request.tokens = vec![1; MAX_TOKENS + 1];
        assert!(matches!(
            validate(&request),
            Err(KokoroError::InvalidInput(_))
        ));
    }

    #[test]
    fn validation_rejects_wrong_style_length() {
        let mut request = request();
        request.style.pop();
        assert!(matches!(
            validate(&request),
            Err(KokoroError::InvalidInput(_))
        ));
    }

    #[test]
    fn validation_rejects_bad_speed() {
        for speed in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let mut request = request();
            request.speed = speed;
            assert!(matches!(
                validate(&request),
                Err(KokoroError::InvalidInput(_))
            ));
        }
    }

    #[test]
    fn voice_row_is_little_endian_f32() {
        let root = temp_root("voice-row");
        fs::create_dir_all(&root).unwrap();
        let path = root.join("voice.bin");
        let mut bytes = vec![0_u8; VOICE_ROWS * STYLE_DIM * 4];
        for (index, value) in [1.0_f32, 2.0, 3.0].iter().enumerate() {
            bytes[STYLE_DIM * 4 + index * 4..STYLE_DIM * 4 + index * 4 + 4]
                .copy_from_slice(&value.to_le_bytes());
        }
        fs::write(&path, &bytes).unwrap();

        let row = load_voice_row(&path, 1).unwrap();

        assert_eq!(row.len(), STYLE_DIM);
        assert_eq!(&row[..3], &[1.0, 2.0, 3.0]);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_assets_fail_before_model_load() {
        let root = temp_root("missing-assets");
        let store = ModelStore::new(&root);

        match KokoroModel::load(&store) {
            Err(KokoroError::Assets(_)) => {}
            Err(other) => panic!("expected an asset error, got {other}"),
            Ok(_) => panic!("model loaded without assets"),
        }
    }

    #[test]
    fn corrupt_assets_fail_before_model_load() {
        let root = temp_root("corrupt-assets");
        fs::create_dir_all(root.join("kokoro")).unwrap();
        fs::write(root.join(MODEL.path), b"not the model").unwrap();
        let store = ModelStore::new(&root);

        match KokoroModel::load(&store) {
            Err(KokoroError::Assets(AssetError::SizeMismatch { .. })) => {}
            Err(other) => panic!("expected a size mismatch, got {other}"),
            Ok(_) => panic!("model loaded with a corrupt asset"),
        }

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn physical_cores_count_unique_package_and_core_pairs() {
        let cpuinfo = "\
processor\t: 0
physical id\t: 0
core id\t\t: 0
cpu cores\t: 2

processor\t: 1
physical id\t: 0
core id\t\t: 1
cpu cores\t: 2

processor\t: 2
physical id\t: 1
core id\t\t: 0
cpu cores\t: 2

processor\t: 3
physical id\t: 1
core id\t\t: 1
cpu cores\t: 2
";

        assert_eq!(physical_cores_in(cpuinfo), 4);
    }

    #[test]
    fn physical_cores_fall_back_to_cpu_cores_without_topology_ids() {
        let cpuinfo = "\
processor\t: 0
cpu cores\t: 3

processor\t: 1
cpu cores\t: 3
";

        assert_eq!(physical_cores_in(cpuinfo), 3);
    }

    #[test]
    fn the_default_thread_count_scales_with_physical_cores() {
        assert_eq!(default_threads_for(1), 1);
        assert_eq!(default_threads_for(4), 3);
        assert_eq!(default_threads_for(8), 7);
        assert_eq!(default_threads_for(16), 15);
        assert_eq!(default_threads_for(32), 31);
    }

    #[test]
    fn the_launch_default_has_no_static_cap() {
        assert!(default_intra_threads() >= 1);
        assert_eq!(
            default_intra_threads(),
            default_threads_for(physical_cores())
        );
    }

    #[test]
    fn wrong_voice_size_is_rejected() {
        let root = temp_root("voice-size");
        fs::create_dir_all(&root).unwrap();
        let path = root.join("voice.bin");
        fs::write(&path, [0_u8; 4]).unwrap();

        assert!(matches!(
            load_voice_row(&path, 0),
            Err(KokoroError::InvalidInput(_))
        ));

        fs::remove_dir_all(root).unwrap();
    }
}
