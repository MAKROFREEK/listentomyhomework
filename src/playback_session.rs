//! Plays the document's TTS blocks with a generation and decode look-ahead.
//! Synthesis runs on the worker thread; `poll` advances the block queue and
//! decodes finished blocks on the caller's frame.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::io::Cursor;
use std::ops::Range;

use crate::audio_output::AudioOutput;
use crate::kokoro::SAMPLE_RATE;
use crate::playback::{PREBUFFER_MS, PlaybackPosition, Timeline};
use crate::pronunciation::PronunciationMap;
use crate::timing::TimedWord;
use crate::tts::Block;
use crate::tts_worker::{TtsError, TtsJob, TtsRequest, TtsWorker};

/// TTS blocks kept generating ahead of the block being heard.
const GENERATION_AHEAD: usize = 6;
/// Blocks decoded and queued beyond the block being heard.
const DECODED_AHEAD: usize = 2;
/// Rough speech pace used for the transport clock before audio exists.
const SPEECH_CHARS_PER_SECOND: f64 = 13.75;

fn speech_chars_per_second(speed_percent: u16) -> f64 {
    SPEECH_CHARS_PER_SECOND * f64::from(speed_percent) / 100.0
}

/// One TTS block in playback order, with its place in the visual paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackBlock {
    pub paragraph: usize,
    pub source: Range<usize>,
    pub text: String,
}

impl PlaybackBlock {
    pub fn new(paragraph: usize, block: Block) -> Self {
        Self {
            paragraph,
            source: block.source().clone(),
            text: block.text().to_owned(),
        }
    }
}

/// Where a new session starts: a visual paragraph and optionally a character
/// offset (a clicked or cursor word) inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartTarget {
    pub paragraph: usize,
    pub source: Option<usize>,
}

struct QueuedBlock {
    index: usize,
    start: f64,
}

pub struct PlaybackPlayer {
    worker: TtsWorker,
    output: AudioOutput,
    schedule: Vec<PlaybackBlock>,
    content_hash: String,
    voice: String,
    speed_percent: u16,
    /// Digest of the pronunciation overrides the synthesizer was built with.
    pronunciations: String,
    jobs: BTreeMap<usize, TtsJob>,
    timeline: Timeline,
    queued: VecDeque<QueuedBlock>,
    /// Next schedule block to decode and queue.
    next_block: usize,
    /// Block being heard (or the first block before audio starts).
    current_block: usize,
    /// Character offset to start the first block at, from a word target.
    start_source: Option<usize>,
    /// Samples to skip in the first decoded block, from a time seek.
    pending_skip: usize,
    paused: bool,
    /// False until the first decoded block reaches the prebuffer threshold.
    started: bool,
    /// Character offset of the block being heard. Used for the transport clock.
    chars_before: usize,
    /// Total speech characters in the schedule.
    total_chars: usize,
    /// False until the queue reports a position inside the new timeline.
    /// Guards against reading the previous session's final position.
    position_valid: bool,
    state: State,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    Generating,
    Playing,
    Paused,
    Finished,
}

impl PlaybackPlayer {
    /// Sets the output gain without touching playback, positions, or the cache.
    pub fn set_volume(&mut self, volume: f32) {
        self.output.set_volume(volume);
    }

    pub fn new(worker: TtsWorker, output: AudioOutput) -> Self {
        Self {
            worker,
            output,
            schedule: Vec::new(),
            content_hash: String::new(),
            voice: String::new(),
            speed_percent: 100,
            pronunciations: String::new(),
            jobs: BTreeMap::new(),
            timeline: Timeline::new(),
            queued: VecDeque::new(),
            next_block: 0,
            current_block: 0,
            start_source: None,
            pending_skip: 0,
            paused: false,
            started: false,
            position_valid: false,
            chars_before: 0,
            total_chars: 0,
            state: State::Idle,
        }
    }

    /// Starts playback of the whole document at `target`. Any previous audio is
    /// stopped and all queued generation is cancelled.
    pub fn start(
        &mut self,
        content_hash: &str,
        schedule: Vec<PlaybackBlock>,
        target: StartTarget,
        voice: &str,
        speed_percent: u16,
        pronunciations: &str,
    ) {
        self.cancel_jobs();
        let Some(start) = find_start_block(&schedule, target) else {
            self.output.clear();
            self.state = State::Idle;
            return;
        };

        self.schedule = schedule;
        self.total_chars = self
            .schedule
            .iter()
            .map(|block| block.text.chars().count())
            .sum();
        self.content_hash = content_hash.to_owned();
        self.voice = voice.to_owned();
        self.speed_percent = speed_percent;
        self.pronunciations = pronunciations.to_owned();
        self.rewind(start, 0.0, target.source, false);
    }

    /// Moves the playhead by `seconds`, clamped to the queued timeline. A
    /// paused player stays paused; a finished one resumes playing.
    pub fn seek_by(&mut self, seconds: f64) {
        let duration = self.timeline.duration_seconds();
        if duration <= 0.0 {
            return;
        }

        let was_paused = self.state == State::Paused;
        let current = match self.state {
            State::Playing | State::Paused if self.position_valid => self.output.position_seconds(),
            State::Playing | State::Paused => 0.0,
            State::Finished => duration,
            State::Idle | State::Generating => return,
        };
        let target = seek_target(current, seconds, duration);
        let Some(block) = self.queued.iter().rev().find(|block| block.start <= target) else {
            return;
        };

        let offset = target - block.start;
        let index = block.index;
        self.rewind(index, offset, None, was_paused);
    }

    /// Changes the synthesis speed. The audio cache key includes speed, so a
    /// playing block restarts at the spoken word under the new speed. A paused
    /// player only records the speed; the next start uses it from the cursor.
    pub fn change_speed(&mut self, speed_percent: u16) {
        if self.speed_percent == speed_percent {
            return;
        }
        self.speed_percent = speed_percent;
        self.restart_at_current_word();
    }

    /// Changes the voice or blend. The cache key includes the voice string, so
    /// a playing block restarts at the spoken word under the new voice. A paused
    /// player only records the voice; the next start uses it from the cursor.
    pub fn change_voice(&mut self, voice: &str) {
        if self.voice == voice {
            return;
        }
        self.voice = voice.to_owned();
        self.restart_at_current_word();
    }

    /// The pronunciation digest the worker was last given.
    pub fn pronunciation_digest(&self) -> &str {
        &self.pronunciations
    }

    /// Swaps the pronunciation map in the live worker without reloading the
    /// model. The cache key includes the digest, so in-flight jobs using the
    /// old map are cancelled. Playing or generating restarts at the current
    /// spoken word; paused, idle, or finished only records the new map.
    pub fn set_pronunciations(&mut self, pronunciations: &PronunciationMap) {
        let digest = pronunciations.digest();
        if self.pronunciations == digest {
            return;
        }
        self.cancel_jobs();
        self.worker.set_pronunciations(pronunciations.clone());
        self.pronunciations = digest;
        match self.state {
            State::Generating | State::Playing => self.restart_at_current_word(),
            State::Idle | State::Paused | State::Finished => {}
        }
    }

    fn restart_at_current_word(&mut self) {
        match self.state {
            State::Idle | State::Paused | State::Finished => {}
            State::Generating => {
                let block = self.current_block;
                let source = self.start_source;
                self.rewind(block, 0.0, source, false);
            }
            State::Playing => {
                let Some(position) = self.highlight() else {
                    return;
                };
                let target = StartTarget {
                    paragraph: position.paragraph,
                    source: Some(position.source.start),
                };
                let Some(index) = find_start_block(&self.schedule, target) else {
                    return;
                };
                self.rewind(index, 0.0, Some(position.source.start), false);
            }
        }
    }

    /// Pauses an audible session. Does nothing while generating or already
    /// paused, matching the play/pause toggle.
    pub fn pause(&mut self) {
        if self.state == State::Playing {
            self.output.pause();
            self.paused = true;
            self.state = State::Paused;
        }
    }

    /// Stops playback for a document switch. A generating player is cancelled
    /// instead of being left to start when its prebuffer fills.
    pub fn stop(&mut self) {
        if matches!(self.state, State::Playing | State::Generating) {
            self.cancel_jobs();
            self.output.pause();
            self.paused = true;
            self.state = State::Paused;
        }
    }

    pub fn toggle(&mut self) -> bool {
        match self.state {
            State::Playing => {
                self.pause();
                true
            }
            State::Generating => true,
            State::Idle | State::Paused | State::Finished => false,
        }
    }

    /// Advances the generation and decode windows and playback completion.
    /// Returns true while the caller should keep repainting.
    pub fn poll(&mut self) -> Result<bool, PlaybackError> {
        if matches!(self.state, State::Idle | State::Finished | State::Paused) {
            return Ok(false);
        }

        if !self.position_valid {
            let position = self.output.position_seconds();
            if position < self.timeline.duration_seconds() || self.timeline.is_empty() {
                self.position_valid = true;
            }
        }
        if self.position_valid {
            self.advance_current();
        }

        self.ensure_generation();
        self.decode_ready()?;
        self.ensure_generation();

        if self.next_block >= self.schedule.len()
            && self.jobs.is_empty()
            && (self.timeline.is_empty()
                || (self.position_valid
                    && self.output.position_seconds() >= self.timeline.duration_seconds()))
        {
            self.output.pause();
            self.state = State::Finished;
            return Ok(false);
        }

        Ok(matches!(self.state, State::Generating | State::Playing))
    }

    /// The spoken paragraph and word. While generating, the paragraph is known
    /// but no word is highlighted yet.
    pub fn highlight(&self) -> Option<PlaybackPosition> {
        match self.state {
            State::Generating => {
                self.schedule
                    .get(self.current_block)
                    .map(|block| PlaybackPosition {
                        paragraph: block.paragraph,
                        source: 0..0,
                    })
            }
            State::Playing | State::Paused => {
                let seconds = if self.position_valid {
                    self.output.position_seconds()
                } else {
                    0.0
                };
                self.timeline.position_at(seconds)
            }
            State::Finished => self.timeline.position_at(self.timeline.duration_seconds()),
            State::Idle => None,
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.state, State::Generating | State::Playing)
    }

    pub fn is_playing(&self) -> bool {
        self.state == State::Playing
    }

    /// True until the first decoded block reaches the output prebuffer.
    pub fn is_generating(&self) -> bool {
        self.state == State::Generating
    }

    /// Seconds of audio consumed by the output device since the last rewind.
    pub fn position_seconds(&self) -> f64 {
        self.output.position_seconds()
    }

    /// Estimated elapsed and total speech time for the transport clock. The
    /// estimate is character based; the elapsed side adds the consumed audio in
    /// the current block so it still advances between block boundaries.
    pub fn timing(&self) -> (f64, f64) {
        let rate = speech_chars_per_second(self.speed_percent);
        let total = self.total_chars as f64 / rate.max(1.0);
        if self.state == State::Finished {
            return (total, total);
        }
        let consumed =
            if matches!(self.state, State::Playing | State::Paused) && self.position_valid {
                self.output.position_seconds()
            } else {
                0.0
            };
        let elapsed = self.chars_before as f64 / rate.max(1.0) + consumed;
        (elapsed.min(total), total)
    }

    /// Seeks to a fraction of the document, choosing the block that contains
    /// that character offset. Keeps the paused state.
    pub fn seek_fraction(&mut self, fraction: f64) {
        if self.schedule.is_empty() || self.total_chars == 0 {
            return;
        }
        let target = (self.total_chars as f64 * fraction.clamp(0.0, 1.0)) as usize;
        let mut chars = 0;
        let mut index = self.schedule.len() - 1;
        for (candidate, block) in self.schedule.iter().enumerate() {
            chars += block.text.chars().count();
            if target < chars {
                index = candidate;
                break;
            }
        }
        let was_paused = self.state == State::Paused;
        self.rewind(index, 0.0, None, was_paused);
    }

    /// Audio seconds per wall second for the most recent synthesis request.
    pub fn real_time_factor(&self) -> Option<f64> {
        self.worker.real_time_factor()
    }

    fn rewind(&mut self, block: usize, offset_seconds: f64, source: Option<usize>, paused: bool) {
        self.cancel_jobs();
        self.output.clear();
        self.timeline = Timeline::new();
        self.queued.clear();
        self.chars_before = self.schedule[..block.min(self.schedule.len())]
            .iter()
            .map(|block| block.text.chars().count())
            .sum();
        self.next_block = block;
        self.current_block = block;
        self.start_source = source;
        self.pending_skip = sample_offset(offset_seconds, usize::MAX);
        self.paused = paused;
        self.started = false;
        self.position_valid = false;
        self.state = State::Generating;
        self.ensure_generation();
    }

    fn ensure_generation(&mut self) {
        let end = generation_end(self.current_block, self.schedule.len());

        for index in self.next_block..end {
            if self.jobs.contains_key(&index) {
                continue;
            }
            let block = &self.schedule[index];
            let job = self.worker.request(TtsRequest::new(
                &self.content_hash,
                &block.text,
                &self.voice,
                self.speed_percent,
                &self.pronunciations,
            ));
            self.jobs.insert(index, job);
        }
    }

    fn decode_ready(&mut self) -> Result<(), PlaybackError> {
        let prebuffer = f64::from(PREBUFFER_MS) / 1_000.0;

        while self.next_block < self.schedule.len()
            && (wants_decode(self.next_block, self.current_block)
                || (!self.started && self.timeline.duration_seconds() < prebuffer))
        {
            let Some(job) = self.jobs.get(&self.next_block) else {
                break;
            };
            let Some(result) = job.try_wait() else {
                break;
            };
            self.jobs.remove(&self.next_block);

            let index = self.next_block;
            let result = match result {
                Ok(result) => result,
                Err(error) => return Err(self.fail(error.into())),
            };
            let samples = match decode_flac(&result.audio) {
                Ok(samples) => samples,
                Err(error) => return Err(self.fail(error)),
            };

            self.queue_block(index, result.timing, samples);
        }

        self.maybe_start();
        Ok(())
    }

    fn queue_block(&mut self, index: usize, mut timing: Vec<TimedWord>, samples: Vec<f32>) {
        let block = &self.schedule[index];
        let offset = block.source.start;
        let is_first = index == self.current_block;

        let mut skip = if is_first { self.pending_skip } else { 0 };
        if is_first && let Some(source) = self.start_source.take() {
            let local = source.saturating_sub(block.source.start);
            if let Some(word) = timing.iter().find(|word| word.source.end > local) {
                skip = word.start_sample;
            }
        }
        self.pending_skip = 0;
        skip = skip.min(samples.len().saturating_sub(1));

        for word in &mut timing {
            word.source = (word.source.start + offset)..(word.source.end + offset);
            word.start_sample = word.start_sample.saturating_sub(skip);
            word.end_sample = word.end_sample.saturating_sub(skip);
        }
        timing.retain(|word| word.end_sample > 0);

        let start = self.timeline.duration_seconds();
        let duration = (samples.len() - skip) as f64 / f64::from(SAMPLE_RATE);
        self.timeline.push(block.paragraph, &timing, duration);
        self.queued.push_back(QueuedBlock { index, start });
        self.output.load(samples[skip..].to_vec(), SAMPLE_RATE, 1);
        self.next_block += 1;
    }

    /// Starts the queue once enough decoded audio is buffered. A document
    /// shorter than the prebuffer starts as soon as no more blocks are coming.
    fn maybe_start(&mut self) {
        if self.started || self.timeline.is_empty() {
            return;
        }

        let duration = self.timeline.duration_seconds();
        let no_more = self.next_block >= self.schedule.len() && self.jobs.is_empty();
        let prebuffer = f64::from(PREBUFFER_MS) / 1_000.0;
        if duration < prebuffer && !no_more {
            return;
        }

        if duration >= prebuffer {
            self.output.play();
        } else {
            self.output.start();
        }
        if self.paused {
            self.output.pause();
            self.state = State::Paused;
        } else {
            self.state = State::Playing;
        }
        self.started = true;
        self.position_valid = false;
    }

    fn fail(&mut self, error: PlaybackError) -> PlaybackError {
        self.cancel_jobs();
        self.state = State::Idle;
        error
    }

    fn advance_current(&mut self) {
        let position = self.output.position_seconds();
        let mut current = self.current_block;

        for block in &self.queued {
            if block.start <= position {
                current = block.index;
            } else {
                break;
            }
        }

        self.current_block = current;
    }

    fn cancel_jobs(&mut self) {
        for (_, job) in std::mem::take(&mut self.jobs) {
            job.cancel();
        }
    }
}

fn find_start_block(schedule: &[PlaybackBlock], target: StartTarget) -> Option<usize> {
    schedule.iter().position(|block| {
        block.paragraph == target.paragraph
            && target.source.is_none_or(|source| block.source.end > source)
    })
}

fn generation_end(current_block: usize, block_count: usize) -> usize {
    current_block
        .saturating_add(GENERATION_AHEAD + 1)
        .min(block_count)
}

fn wants_decode(next_block: usize, current_block: usize) -> bool {
    next_block <= current_block.saturating_add(DECODED_AHEAD)
}

fn sample_offset(origin_seconds: f64, sample_count: usize) -> usize {
    ((origin_seconds.max(0.0) * f64::from(SAMPLE_RATE)).round() as usize)
        .min(sample_count.saturating_sub(1))
}

fn seek_target(current_seconds: f64, delta_seconds: f64, duration: f64) -> f64 {
    (current_seconds + delta_seconds).clamp(0.0, duration)
}

#[derive(Debug)]
pub enum PlaybackError {
    Synthesis(TtsError),
    Decode(String),
}

impl fmt::Display for PlaybackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Synthesis(error) => write!(formatter, "playback synthesis failed: {error}"),
            Self::Decode(message) => write!(formatter, "cached audio decode failed: {message}"),
        }
    }
}

impl std::error::Error for PlaybackError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Synthesis(error) => Some(error),
            Self::Decode(_) => None,
        }
    }
}

impl From<TtsError> for PlaybackError {
    fn from(error: TtsError) -> Self {
        Self::Synthesis(error)
    }
}

/// Decodes a cached 24 kHz mono FLAC block into f32 samples.
pub fn decode_flac(bytes: &[u8]) -> Result<Vec<f32>, PlaybackError> {
    let mut reader = claxon::FlacReader::new(Cursor::new(bytes))
        .map_err(|error| PlaybackError::Decode(error.to_string()))?;
    let info = reader.streaminfo();
    if info.channels != 1 || info.sample_rate != SAMPLE_RATE {
        return Err(PlaybackError::Decode(format!(
            "cached audio is {} Hz with {} channels, expected {SAMPLE_RATE} Hz mono",
            info.sample_rate, info.channels
        )));
    }

    let mut samples = Vec::with_capacity(info.samples.unwrap_or(0) as usize);
    for sample in reader.samples() {
        samples.push(
            sample.map_err(|error| PlaybackError::Decode(error.to_string()))? as f32 / 32_768.0,
        );
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;

    fn block(paragraph: usize, source: Range<usize>) -> PlaybackBlock {
        PlaybackBlock {
            paragraph,
            source,
            text: "text".to_owned(),
        }
    }

    fn encode(samples: &[f32]) -> Vec<u8> {
        let samples: Vec<i32> = samples
            .iter()
            .map(|sample| (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i32)
            .collect();
        let config = flacenc::config::Encoder::default().into_verified().unwrap();
        let source =
            flacenc::source::MemSource::from_samples(&samples, 1, 16, SAMPLE_RATE as usize);
        let stream =
            flacenc::encode_with_fixed_block_size(&config, source, config.block_size).unwrap();
        let mut sink = flacenc::bitsink::ByteSink::new();
        stream.write(&mut sink).unwrap();
        sink.as_slice().to_vec()
    }

    #[test]
    fn cached_flac_decodes_to_mono_samples() {
        let mut waveform = vec![0.0; 16];
        waveform[1] = 0.5;
        waveform[2] = -0.5;
        waveform[3] = 0.25;

        let samples = decode_flac(&encode(&waveform)).unwrap();

        assert_eq!(samples.len(), waveform.len());
        assert!(samples[1] > 0.49 && samples[1] < 0.51);
        assert!(samples[2] > -0.51 && samples[2] < -0.49);
        assert!(samples[3] > 0.24 && samples[3] < 0.26);
    }

    #[test]
    fn non_flac_bytes_are_an_error() {
        assert!(decode_flac(b"not flac").is_err());
    }

    #[test]
    fn seek_targets_clamp_to_the_queued_timeline() {
        assert_eq!(seek_target(5.0, 10.0, 12.0), 12.0);
        assert_eq!(seek_target(2.0, -10.0, 12.0), 0.0);
        assert_eq!(seek_target(2.0, 3.0, 12.0), 5.0);
    }

    #[test]
    fn sample_offsets_round_and_stay_inside_the_buffer() {
        assert_eq!(sample_offset(0.0, 24_000), 0);
        assert_eq!(sample_offset(0.5, 24_000), 12_000);
        assert_eq!(sample_offset(99.0, 24_000), 23_999);
        assert_eq!(sample_offset(0.0, 0), 0);
    }

    #[test]
    fn the_generation_window_keeps_six_blocks_ahead() {
        assert_eq!(generation_end(0, 20), 7);
        assert_eq!(generation_end(3, 20), 10);
        assert_eq!(generation_end(18, 20), 20);
        assert_eq!(generation_end(0, 0), 0);
    }

    #[test]
    fn decoding_keeps_two_blocks_ahead_of_the_current_block() {
        assert!(wants_decode(0, 0));
        assert!(wants_decode(2, 0));
        assert!(!wants_decode(3, 0));
        assert!(wants_decode(5, 3));
        assert!(!wants_decode(6, 3));
    }

    #[test]
    fn a_target_lands_on_its_paragraph_block() {
        let schedule = vec![
            block(0, 0..10),
            block(0, 10..20),
            block(1, 0..5),
            block(2, 0..8),
        ];

        assert_eq!(
            find_start_block(
                &schedule,
                StartTarget {
                    paragraph: 0,
                    source: None
                }
            ),
            Some(0)
        );
        assert_eq!(
            find_start_block(
                &schedule,
                StartTarget {
                    paragraph: 0,
                    source: Some(15)
                }
            ),
            Some(1)
        );
        assert_eq!(
            find_start_block(
                &schedule,
                StartTarget {
                    paragraph: 2,
                    source: None
                }
            ),
            Some(3)
        );
        assert_eq!(
            find_start_block(
                &schedule,
                StartTarget {
                    paragraph: 9,
                    source: None
                }
            ),
            None
        );
    }
}
