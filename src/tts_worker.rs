//! One dedicated inference thread that turns a TTS block into cached FLAC
//! audio and word timing.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use flacenc::component::BitRepr;
use flacenc::error::Verify;

use crate::audio_cache::{AudioCache, CachedTtsBlock};
use crate::g2p::{EnglishG2p, G2p, phoneme_tokens};
use crate::kokoro::{
    KokoroError, KokoroModel, SAMPLE_RATE, STYLE_DIM, SynthesisRequest, VOICE_ROWS, load_voice_row,
};
use crate::model_assets::ModelStore;
use crate::pronunciation::PronunciationMap;
use crate::timing::{TimedWord, TimingError, word_timings};
use crate::tts::CacheKey;
use crate::voice::VoiceMix;

/// One TTS block to synthesize. The cache key is built once from the same
/// request fields the synthesizer reads, so the key and the request agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtsRequest {
    key: CacheKey,
    text: String,
    voice: String,
    speed_percent: u16,
}

impl TtsRequest {
    pub fn new(
        content_hash: impl Into<String>,
        text: impl Into<String>,
        voice: impl Into<String>,
        speed_percent: u16,
        pronunciations: &str,
    ) -> Self {
        let text = text.into();
        let voice = voice.into();
        Self {
            key: CacheKey::new(content_hash, &text, &voice, speed_percent, pronunciations),
            text,
            voice,
            speed_percent,
        }
    }

    pub fn cache_key(&self) -> CacheKey {
        self.key.clone()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn voice(&self) -> &str {
        &self.voice
    }

    pub fn speed_percent(&self) -> u16 {
        self.speed_percent
    }
}

/// A waveform and the word timing that belongs to one block. Sample offsets in
/// the timing are relative to the start of the waveform.
#[derive(Debug, Clone, PartialEq)]
pub struct SynthesizedTtsBlock {
    pub waveform: Vec<f32>,
    pub timing: Vec<TimedWord>,
}

/// The inference side of the worker. Implementations own the model and may be
/// expensive to construct, so one instance stays on the worker thread.
pub trait SpeechSynthesizer: Send + 'static {
    fn synthesize(
        &mut self,
        text: &str,
        voice: &str,
        speed: f32,
    ) -> Result<SynthesizedTtsBlock, TtsError>;

    /// Replaces the active pronunciation map without reloading the model.
    fn set_pronunciations(&mut self, pronunciations: &PronunciationMap);
}

/// One finished block. `audio` is FLAC bytes; `timing` uses block-relative
/// sample offsets and source character ranges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtsResult {
    pub audio: Vec<u8>,
    pub timing: Vec<TimedWord>,
    pub cache_hit: bool,
}

#[derive(Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct TtsJob {
    cancel: CancelToken,
    result: Receiver<Result<TtsResult, TtsError>>,
}

impl TtsJob {
    /// Requests cancellation. A blocked or queued generation is skipped; one
    /// already synthesizing finishes and discards its result without writing.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    pub fn wait(self) -> Result<TtsResult, TtsError> {
        self.result.recv().map_err(|_| TtsError::ThreadGone)?
    }

    /// Non-blocking result check for a frame-driven caller.
    pub fn try_wait(&self) -> Option<Result<TtsResult, TtsError>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(TtsError::ThreadGone)),
        }
    }
}

pub struct TtsWorker {
    cache: AudioCache,
    commands: Sender<Command>,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    real_time_factor: Arc<Mutex<Option<f64>>>,
}

enum Command {
    Synthesize {
        request: TtsRequest,
        cancel: CancelToken,
        reply: Sender<Result<TtsResult, TtsError>>,
    },
    SetPronunciations(PronunciationMap),
    Shutdown,
}

impl TtsWorker {
    /// Starts the inference thread. Cache hits are served on the caller's
    /// thread so they never wait behind synthesis.
    pub fn spawn<S: SpeechSynthesizer>(synthesizer: S, cache: AudioCache) -> Self {
        let (commands, receiver) = mpsc::channel();
        let worker_cache = cache.clone();
        let stopped = Arc::new(AtomicBool::new(false));
        let worker_stopped = Arc::clone(&stopped);
        let real_time_factor = Arc::new(Mutex::new(None));
        let worker_rtf = Arc::clone(&real_time_factor);
        let thread = thread::spawn(move || {
            run(
                receiver,
                Box::new(synthesizer),
                worker_cache,
                worker_stopped,
                worker_rtf,
            )
        });

        Self {
            cache,
            commands,
            stopped,
            thread: Some(thread),
            real_time_factor,
        }
    }

    /// Audio seconds produced per wall second for the most recent cache miss.
    pub fn real_time_factor(&self) -> Option<f64> {
        *self
            .real_time_factor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn request(&self, request: TtsRequest) -> TtsJob {
        let cancel = CancelToken::default();
        let (reply, result) = mpsc::channel();

        match self.cache.read_block(&request.cache_key()) {
            Some(block) => {
                let _ = reply.send(Ok(cached_result(block)));
            }
            None => {
                let fallback = reply.clone();
                if self
                    .commands
                    .send(Command::Synthesize {
                        request,
                        cancel: cancel.clone(),
                        reply,
                    })
                    .is_err()
                {
                    let _ = fallback.send(Err(TtsError::ThreadGone));
                }
            }
        }

        TtsJob { cancel, result }
    }

    /// Queues a live pronunciation-map swap. Channel order puts it after any
    /// cancelled in-flight job and before every later synthesis request.
    pub fn set_pronunciations(&self, pronunciations: PronunciationMap) {
        let _ = self
            .commands
            .send(Command::SetPronunciations(pronunciations));
    }
}

impl Drop for TtsWorker {
    fn drop(&mut self) {
        // Pending jobs stop instead of running to completion during shutdown.
        self.stopped.store(true, Ordering::SeqCst);
        let _ = self.commands.send(Command::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    commands: Receiver<Command>,
    mut synthesizer: Box<dyn SpeechSynthesizer>,
    cache: AudioCache,
    stopped: Arc<AtomicBool>,
    real_time_factor: Arc<Mutex<Option<f64>>>,
) {
    while !stopped.load(Ordering::SeqCst) {
        let Ok(command) = commands.recv() else {
            break;
        };

        match command {
            Command::Synthesize {
                request,
                cancel,
                reply,
            } => {
                let _ = reply.send(process(
                    &mut *synthesizer,
                    &cache,
                    &request,
                    &cancel,
                    &real_time_factor,
                ));
            }
            Command::SetPronunciations(pronunciations) => {
                synthesizer.set_pronunciations(&pronunciations);
            }
            Command::Shutdown => break,
        }
    }
}

fn process(
    synthesizer: &mut dyn SpeechSynthesizer,
    cache: &AudioCache,
    request: &TtsRequest,
    cancel: &CancelToken,
    real_time_factor: &Mutex<Option<f64>>,
) -> Result<TtsResult, TtsError> {
    if cancel.is_cancelled() {
        return Err(TtsError::Cancelled);
    }

    let key = request.cache_key();
    if let Some(block) = cache.read_block(&key) {
        return Ok(cached_result(block));
    }

    let started = Instant::now();
    let speed = f32::from(request.speed_percent()) / 100.0;
    let synthesized = synthesizer.synthesize(request.text(), request.voice(), speed)?;

    if cancel.is_cancelled() {
        return Err(TtsError::Cancelled);
    }

    let audio = encode_flac(&synthesized.waveform)?;
    if cancel.is_cancelled() {
        return Err(TtsError::Cancelled);
    }
    cache
        .write_block(&key, &audio, &synthesized.timing)
        .map_err(TtsError::Cache)?;

    let audio_seconds = synthesized.waveform.len() as f64 / f64::from(SAMPLE_RATE);
    let wall_seconds = started.elapsed().as_secs_f64();
    if wall_seconds > 0.0 {
        *real_time_factor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(audio_seconds / wall_seconds);
    }

    Ok(TtsResult {
        audio,
        timing: synthesized.timing,
        cache_hit: false,
    })
}

fn cached_result(block: CachedTtsBlock) -> TtsResult {
    TtsResult {
        audio: block.audio,
        timing: block.timing,
        cache_hit: true,
    }
}

/// Encodes mono f32 samples at 24 kHz as 16-bit FLAC. The cache stores FLAC so
/// blocks stay lossless and half the size of WAV.
fn encode_flac(waveform: &[f32]) -> Result<Vec<u8>, TtsError> {
    if waveform.is_empty() {
        return Err(TtsError::Encode("waveform is empty".to_owned()));
    }

    let samples: Vec<i32> = waveform
        .iter()
        .map(|sample| {
            if sample.is_finite() {
                (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i32
            } else {
                0
            }
        })
        .collect();

    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, error)| TtsError::Encode(error.to_string()))?;
    let source = flacenc::source::MemSource::from_samples(&samples, 1, 16, SAMPLE_RATE as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|error| TtsError::Encode(error.to_string()))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|error| TtsError::Encode(error.to_string()))?;

    Ok(sink.as_slice().to_vec())
}

/// The real Kokoro path: English G2P, ONNX synthesis, then duration-based word
/// timing. The voice row is chosen by input token count, matching Kokoro.
pub struct KokoroSynthesizer {
    model: KokoroModel,
    g2p: EnglishG2p,
    voices: PathBuf,
    espeak_root: PathBuf,
}

impl KokoroSynthesizer {
    pub fn load(store: &ModelStore) -> Result<Self, KokoroError> {
        Self::load_with_threads(
            store,
            crate::kokoro::resolve_intra_threads(None),
            &PronunciationMap::default(),
        )
    }

    pub fn load_with_threads(
        store: &ModelStore,
        threads: usize,
        pronunciations: &PronunciationMap,
    ) -> Result<Self, KokoroError> {
        let espeak_root = store
            .root()
            .parent()
            .map_or_else(|| store.root().to_path_buf(), Path::to_path_buf);
        Ok(Self {
            model: KokoroModel::load_with_threads(store, threads)?,
            g2p: EnglishG2p::with_pronunciations_in(pronunciations, &espeak_root),
            voices: store.root().join("kokoro/voices"),
            espeak_root,
        })
    }

    pub fn from_data(data: &crate::app_data::AppData) -> Result<Self, KokoroError> {
        Self::load(&ModelStore::from_app_data(data))
    }

    pub fn from_data_with_threads(
        data: &crate::app_data::AppData,
        threads: usize,
        pronunciations: &PronunciationMap,
    ) -> Result<Self, KokoroError> {
        Self::load_with_threads(&ModelStore::from_app_data(data), threads, pronunciations)
    }
}

impl SpeechSynthesizer for KokoroSynthesizer {
    fn synthesize(
        &mut self,
        text: &str,
        voice: &str,
        speed: f32,
    ) -> Result<SynthesizedTtsBlock, TtsError> {
        self.synthesize_span(text, voice, speed)
    }

    fn set_pronunciations(&mut self, pronunciations: &PronunciationMap) {
        self.g2p = EnglishG2p::with_pronunciations_in(pronunciations, &self.espeak_root);
    }
}

impl KokoroSynthesizer {
    /// Synthesizes one span. A span whose phoneme tokens exceed the voice row
    /// table is split at a word boundary and stitched back together, so a
    /// long TTS block cannot fail on the 510-row voice pack.
    fn synthesize_span(
        &mut self,
        text: &str,
        voice: &str,
        speed: f32,
    ) -> Result<SynthesizedTtsBlock, TtsError> {
        let tokenized = self
            .g2p
            .tokenize(text)
            .map_err(|error| TtsError::Synthesis(error.to_string()))?;
        let tokens = phoneme_tokens(&tokenized.phonemes);
        if tokens.is_empty() {
            return Err(TtsError::Synthesis(
                "text has no Kokoro phonemes".to_owned(),
            ));
        }
        if tokens.len() >= VOICE_ROWS {
            let Some(split) = split_synthesis_text(text) else {
                return Err(TtsError::Synthesis(format!(
                    "{} tokens exceeds the {VOICE_ROWS}-row voice pack",
                    tokens.len()
                )));
            };
            return self.synthesize_split_regions(text, split, voice, speed);
        }

        let style = voice_style(&self.voices, voice, tokens.len())?;
        let synthesis = self.model.synthesize(&SynthesisRequest {
            tokens,
            style,
            speed,
        })?;
        let timing = word_timings(text, &tokenized.tokens, &synthesis.durations)?;

        Ok(SynthesizedTtsBlock {
            waveform: synthesis.waveform,
            timing,
        })
    }

    fn synthesize_split_regions(
        &mut self,
        text: &str,
        split: usize,
        voice: &str,
        speed: f32,
    ) -> Result<SynthesizedTtsBlock, TtsError> {
        let byte = text
            .char_indices()
            .nth(split)
            .map_or(text.len(), |(byte, _)| byte);
        let (left, right) = text.split_at(byte);
        let left_offset = left.chars().count();

        let mut left_result = self.synthesize_span(left, voice, speed)?;
        let mut right_result = self.synthesize_span(right, voice, speed)?;

        let sample_offset = left_result.waveform.len();
        left_result.waveform.append(&mut right_result.waveform);
        for word in &mut right_result.timing {
            word.start_sample += sample_offset;
            word.end_sample += sample_offset;
            word.source = (word.source.start + left_offset)..(word.source.end + left_offset);
        }
        left_result.timing.append(&mut right_result.timing);

        Ok(left_result)
    }
}

/// Chooses a word start near the middle of the span. A single long word falls
/// back to a character split so the caller always makes progress.
fn split_synthesis_text(text: &str) -> Option<usize> {
    let count = text.chars().count();
    if count < 2 {
        return None;
    }
    let half = count / 2;
    let words = crate::reading::word_ranges(text);

    words
        .iter()
        .skip(1)
        .map(|range| range.start)
        .filter(|start| *start > 0 && *start < count)
        .min_by_key(|start| start.abs_diff(half))
        .or(Some(half))
}

fn voice_path(voices: &Path, voice: &str) -> PathBuf {
    voices.join(format!("{voice}.bin"))
}

/// Blends the selected style row from each voice in the override. Weights are
/// normalized by the parser, so `af_heart` and `af_heart(1)` sound identical.
fn voice_style(voices: &Path, voice: &str, row: usize) -> Result<Vec<f32>, TtsError> {
    let mix = VoiceMix::parse(voice)
        .map_err(|error| TtsError::Synthesis(format!("invalid voice \"{voice}\": {error}")))?;
    let mut style = vec![0.0; STYLE_DIM];

    for component in mix.components() {
        let voice_row = load_voice_row(&voice_path(voices, &component.name), row)?;
        for (sample, value) in style.iter_mut().zip(voice_row) {
            *sample += value * component.weight;
        }
    }

    Ok(style)
}

#[derive(Debug)]
pub enum TtsError {
    Cancelled,
    Synthesis(String),
    Timing(TimingError),
    Encode(String),
    Cache(io::Error),
    ThreadGone,
}

impl fmt::Display for TtsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => formatter.write_str("TTS generation was cancelled"),
            Self::Synthesis(message) => write!(formatter, "synthesis failed: {message}"),
            Self::Timing(error) => write!(formatter, "word timing failed: {error}"),
            Self::Encode(message) => write!(formatter, "FLAC encoding failed: {message}"),
            Self::Cache(error) => write!(formatter, "audio cache failed: {error}"),
            Self::ThreadGone => formatter.write_str("the TTS worker thread stopped"),
        }
    }
}

impl std::error::Error for TtsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Timing(error) => Some(error),
            Self::Cache(error) => Some(error),
            _ => None,
        }
    }
}

impl From<TimingError> for TtsError {
    fn from(error: TimingError) -> Self {
        Self::Timing(error)
    }
}

impl From<KokoroError> for TtsError {
    fn from(error: KokoroError) -> Self {
        Self::Synthesis(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread::{self, ThreadId};
    use std::time::{SystemTime, UNIX_EPOCH};

    type PronunciationLog = Arc<Mutex<Vec<PronunciationMap>>>;
    type FakeParts = (
        FakeSynthesizer,
        Arc<AtomicUsize>,
        Arc<Mutex<Vec<ThreadId>>>,
        PronunciationLog,
    );
    type GatedParts = (
        FakeSynthesizer,
        Arc<AtomicUsize>,
        mpsc::Receiver<()>,
        mpsc::Sender<()>,
        PronunciationLog,
    );

    struct FakeSynthesizer {
        calls: Arc<AtomicUsize>,
        threads: Arc<Mutex<Vec<ThreadId>>>,
        pronunciations: PronunciationLog,
        gate: Arc<Mutex<Option<mpsc::Receiver<()>>>>,
        started: Option<mpsc::Sender<()>>,
    }

    impl FakeSynthesizer {
        fn new() -> FakeParts {
            let calls = Arc::new(AtomicUsize::new(0));
            let threads = Arc::new(Mutex::new(Vec::new()));
            let pronunciations = Arc::new(Mutex::new(Vec::new()));
            let fake = Self {
                calls: Arc::clone(&calls),
                threads: Arc::clone(&threads),
                pronunciations: Arc::clone(&pronunciations),
                gate: Arc::new(Mutex::new(None)),
                started: None,
            };
            (fake, calls, threads, pronunciations)
        }

        fn gated() -> GatedParts {
            let (fake, calls, _, pronunciations) = Self::new();
            let (started, started_rx) = mpsc::channel();
            let (gate, gate_rx) = mpsc::channel();
            (
                Self {
                    gate: Arc::new(Mutex::new(Some(gate_rx))),
                    started: Some(started),
                    ..fake
                },
                calls,
                started_rx,
                gate,
                pronunciations,
            )
        }
    }

    impl SpeechSynthesizer for FakeSynthesizer {
        fn synthesize(
            &mut self,
            text: &str,
            _voice: &str,
            _speed: f32,
        ) -> Result<SynthesizedTtsBlock, TtsError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.threads.lock().unwrap().push(thread::current().id());

            if let Some(started) = &self.started {
                let _ = started.send(());
            }
            if let Some(gate) = self.gate.lock().unwrap().take() {
                let _ = gate.recv();
            }

            Ok(SynthesizedTtsBlock {
                waveform: vec![0.25; 4_800],
                timing: vec![TimedWord {
                    word: text.to_owned(),
                    start_sample: 0,
                    end_sample: 4_800,
                    source: 0..text.chars().count(),
                }],
            })
        }

        fn set_pronunciations(&mut self, pronunciations: &PronunciationMap) {
            self.pronunciations
                .lock()
                .unwrap()
                .push(pronunciations.clone());
        }
    }

    fn temp_root(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ltmh-{label}-{}-{unique}", std::process::id()))
    }

    fn request(text: &str) -> TtsRequest {
        TtsRequest::new("content", text, "af_heart", 100, "")
    }

    #[test]
    fn split_synthesis_text_prefers_a_middle_word_boundary() {
        let text = "one two three four";
        let split = split_synthesis_text(text).unwrap();
        let byte = text.char_indices().nth(split).unwrap().0;

        assert_eq!(&text[..byte], "one two ");
        assert_eq!(split, 8);
    }

    #[test]
    fn split_synthesis_text_makes_progress_on_a_single_word() {
        assert_eq!(split_synthesis_text("abcdefghij"), Some(5));
        assert_eq!(split_synthesis_text("a"), None);
    }

    #[test]
    fn encoded_audio_decodes_to_the_waveform() {
        let audio = encode_flac(&vec![0.25; 4_800]).unwrap();
        let mut reader = claxon::FlacReader::new(std::io::Cursor::new(&audio)).unwrap();
        let info = reader.streaminfo();

        assert_eq!(info.channels, 1);
        assert_eq!(info.bits_per_sample, 16);
        assert_eq!(info.sample_rate, 24_000);
        let samples: Vec<i32> = reader.samples().map(Result::unwrap).collect();
        assert_eq!(samples.len(), 4_800);
        assert!(samples.iter().all(|sample| (sample - 8_192).abs() <= 1));
    }

    fn write_voice_row(directory: &Path, name: &str, first_value: f32) {
        let mut bytes = vec![0_u8; VOICE_ROWS * STYLE_DIM * size_of::<f32>()];
        bytes[..size_of::<f32>()].copy_from_slice(&first_value.to_le_bytes());
        fs::write(directory.join(format!("{name}.bin")), bytes).unwrap();
    }

    #[test]
    fn a_voice_blend_weights_and_normalizes_style_rows() {
        let root = temp_root("voice-blend");
        fs::create_dir_all(&root).unwrap();
        write_voice_row(&root, "af_heart", 1.0);
        write_voice_row(&root, "am_onyx", 3.0);

        let blend = voice_style(&root, "af_heart(1)+am_onyx(3)", 0).unwrap();
        let single = voice_style(&root, "af_heart", 0).unwrap();

        assert_eq!(blend.len(), STYLE_DIM);
        assert!((blend[0] - 2.5).abs() < 1e-6);
        assert_eq!(single[0], 1.0);
        assert_eq!(single[1], 0.0);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_cache_miss_synthesizes_and_writes_the_block() {
        let root = temp_root("worker-miss");
        let cache = AudioCache::new(&root);
        let (fake, calls, _, _) = FakeSynthesizer::new();
        let worker = TtsWorker::spawn(fake, cache.clone());

        let result = worker.request(request("Hello.")).wait().unwrap();

        assert!(!result.cache_hit);
        assert!(result.audio.starts_with(b"fLaC"));
        assert_eq!(result.timing[0].source, 0..6);
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let key = request("Hello.").cache_key();
        let cached = cache.read_block(&key).unwrap();
        assert_eq!(cached.audio, result.audio);
        assert_eq!(cached.timing, result.timing);

        drop(worker);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_second_request_for_the_same_block_is_a_cache_hit() {
        let root = temp_root("worker-hit");
        let cache = AudioCache::new(&root);
        let (fake, calls, _, _) = FakeSynthesizer::new();
        let worker = TtsWorker::spawn(fake, cache);

        let first = worker.request(request("Hello.")).wait().unwrap();
        let second = worker.request(request("Hello.")).wait().unwrap();

        assert!(!first.cache_hit);
        assert!(second.cache_hit);
        assert_eq!(first.audio, second.audio);
        assert_eq!(first.timing, second.timing);
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        drop(worker);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_queued_duplicate_becomes_a_hit_after_the_first_write() {
        let root = temp_root("worker-queued");
        let cache = AudioCache::new(&root);
        let (fake, calls, started, gate, _) = FakeSynthesizer::gated();
        let worker = TtsWorker::spawn(fake, cache);

        let first = worker.request(request("Hello."));
        started.recv().unwrap();
        let second = worker.request(request("Hello."));
        let _ = gate.send(());

        assert!(!first.wait().unwrap().cache_hit);
        assert!(second.wait().unwrap().cache_hit);
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        drop(worker);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn generation_runs_on_one_dedicated_thread() {
        let root = temp_root("worker-thread");
        let cache = AudioCache::new(&root);
        let (fake, _, threads, _) = FakeSynthesizer::new();
        let worker = TtsWorker::spawn(fake, cache);

        worker.request(request("One.")).wait().unwrap();
        worker.request(request("Two.")).wait().unwrap();

        let threads = threads.lock().unwrap();
        assert_eq!(threads.len(), 2);
        assert_eq!(threads[0], threads[1]);
        assert_ne!(threads[0], thread::current().id());

        drop(worker);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancelling_during_generation_does_not_corrupt_the_cache() {
        let root = temp_root("worker-cancel");
        let cache = AudioCache::new(&root);
        let (fake, calls, started, gate, _) = FakeSynthesizer::gated();
        let worker = TtsWorker::spawn(fake, cache.clone());

        let job = worker.request(request("Hello."));
        started.recv().unwrap();
        job.cancel();
        let _ = gate.send(());

        assert!(matches!(job.wait(), Err(TtsError::Cancelled)));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(cache.read_block(&request("Hello.").cache_key()).is_none());
        assert_eq!(
            std::fs::read_dir(&root).map(|dir| dir.count()).unwrap_or(0),
            0
        );

        let retry = worker.request(request("Hello.")).wait().unwrap();
        assert!(!retry.cache_hit);
        assert!(retry.audio.starts_with(b"fLaC"));
        assert_eq!(calls.load(Ordering::SeqCst), 2);

        drop(worker);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn setting_pronunciations_updates_the_synthesizer_for_later_requests() {
        let root = temp_root("worker-pronunciation");
        let cache = AudioCache::new(&root);
        let (fake, _, _, pronunciations) = FakeSynthesizer::new();
        let worker = TtsWorker::spawn(fake, cache);
        let (map, _) = PronunciationMap::parse("nastenka = Nah-STEN-kuh").unwrap();

        worker.set_pronunciations(map.clone());
        worker.request(request("Hello.")).wait().unwrap();

        assert_eq!(pronunciations.lock().unwrap().as_slice(), &[map]);

        drop(worker);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_pronunciation_update_follows_a_cancelled_inflight_job() {
        let root = temp_root("worker-pronunciation-cancel");
        let cache = AudioCache::new(&root);
        let (fake, calls, started, gate, pronunciations) = FakeSynthesizer::gated();
        let worker = TtsWorker::spawn(fake, cache);
        let (map, _) = PronunciationMap::parse("nastenka = Nah-STEN-kuh").unwrap();

        let old = worker.request(request("Old."));
        started.recv().unwrap();
        old.cancel();
        worker.set_pronunciations(map.clone());
        let _ = gate.send(());

        assert!(matches!(old.wait(), Err(TtsError::Cancelled)));

        worker.request(request("New.")).wait().unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(pronunciations.lock().unwrap().as_slice(), &[map]);

        drop(worker);
        std::fs::remove_dir_all(root).unwrap();
    }
}
