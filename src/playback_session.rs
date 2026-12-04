//! Plays one paragraph's TTS blocks and exposes the spoken word for
//! highlighting. Synthesis and output run on their own threads; `poll`
//! advances a small state machine and decodes finished blocks on the caller's
//! frame. Ticket 30 moves decoding into the prefetch pipeline.

use std::collections::VecDeque;
use std::fmt;
use std::io::Cursor;

use crate::audio_output::AudioOutput;
use crate::kokoro::SAMPLE_RATE;
use crate::playback::{PlaybackPosition, Timeline};
use crate::tts::Block;
use crate::tts_worker::{TtsError, TtsJob, TtsRequest, TtsWorker};

pub struct PlaybackPlayer {
    worker: TtsWorker,
    output: AudioOutput,
    timeline: Timeline,
    /// Paragraph character offset and queued job, in block order.
    pending: VecDeque<(usize, TtsJob)>,
    /// Full decoded session audio. Seek reloads the queue from a sample offset.
    pcm: Vec<f32>,
    /// Paragraph character offset to start at, from the cursor or a click.
    seek_source: Option<usize>,
    /// Global timeline seconds of the first sample now in the queue.
    origin_seconds: f64,
    paragraph: Option<usize>,
    /// False until the queue has reported a position below the new clip's
    /// duration. Guards against reading the previous session's final position.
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
    pub fn new(worker: TtsWorker, output: AudioOutput) -> Self {
        Self {
            worker,
            output,
            timeline: Timeline::new(),
            pending: VecDeque::new(),
            pcm: Vec::new(),
            seek_source: None,
            origin_seconds: 0.0,
            paragraph: None,
            position_valid: false,
            state: State::Idle,
        }
    }

    /// Starts a fresh session for one visual paragraph. Any previous audio is
    /// stopped and queued generation is cancelled. `source` is a character
    /// offset in the paragraph to start at after generation.
    pub fn start(
        &mut self,
        content_hash: &str,
        paragraph: usize,
        blocks: &[Block],
        voice: &str,
        speed_percent: u16,
        source: Option<usize>,
    ) {
        self.cancel_pending();
        self.output.clear();
        self.timeline = Timeline::new();
        self.pcm.clear();
        self.seek_source = source;
        self.origin_seconds = 0.0;
        self.paragraph = Some(paragraph);
        self.position_valid = false;
        self.pending = blocks
            .iter()
            .map(|block| {
                (
                    block.source().start,
                    self.worker.request(TtsRequest::new(
                        content_hash,
                        block.text(),
                        voice,
                        speed_percent,
                    )),
                )
            })
            .collect();
        self.state = if self.pending.is_empty() {
            State::Idle
        } else {
            State::Generating
        };
    }

    /// Advances generation and playback. Returns true while the player is busy
    /// and the caller should keep repainting.
    pub fn poll(&mut self) -> Result<bool, PlaybackError> {
        match self.state {
            State::Generating => self.collect()?,
            State::Playing => {
                let position = self.position_seconds();
                let duration = self.timeline.duration_seconds();

                if !self.position_valid {
                    if position >= duration {
                        return Ok(true);
                    }
                    self.position_valid = true;
                }

                if position >= duration {
                    self.output.pause();
                    self.state = State::Finished;
                    return Ok(false);
                }
            }
            State::Idle | State::Paused | State::Finished => return Ok(false),
        }

        Ok(self.state == State::Generating || self.state == State::Playing)
    }

    fn collect(&mut self) -> Result<(), PlaybackError> {
        let Some(paragraph) = self.paragraph else {
            self.state = State::Idle;
            return Ok(());
        };

        while let Some((_, job)) = self.pending.front() {
            let Some(result) = job.try_wait() else {
                return Ok(());
            };
            let (offset, _) = self.pending.pop_front().unwrap();

            let mut result = match result {
                Ok(result) => result,
                Err(error) => {
                    self.cancel_pending();
                    self.state = State::Idle;
                    return Err(error.into());
                }
            };
            let samples = match decode_flac(&result.audio) {
                Ok(samples) => samples,
                Err(error) => {
                    self.cancel_pending();
                    self.state = State::Idle;
                    return Err(error);
                }
            };

            for word in &mut result.timing {
                word.source = (word.source.start + offset)..(word.source.end + offset);
            }

            let duration = samples.len() as f64 / f64::from(SAMPLE_RATE);
            self.timeline.push(paragraph, &result.timing, duration);
            self.pcm.extend(samples);
        }

        if self.pcm.is_empty() {
            self.state = State::Idle;
            return Ok(());
        }

        let origin = self
            .seek_source
            .and_then(|source| self.timeline.time_at_source(paragraph, source))
            .unwrap_or(0.0);
        self.begin(origin);
        Ok(())
    }

    /// Loads the queue from the first sample at or after `origin` seconds.
    fn begin(&mut self, origin: f64) {
        let duration = self.timeline.duration_seconds();
        let origin = origin.max(0.0);

        if origin >= duration || self.pcm.is_empty() {
            self.output.clear();
            self.origin_seconds = duration;
            self.state = State::Finished;
            return;
        }

        let sample = sample_offset(origin, self.pcm.len());
        self.output.clear();
        self.output
            .load(self.pcm[sample..].to_vec(), SAMPLE_RATE, 1);
        self.output.start();
        self.origin_seconds = sample as f64 / f64::from(SAMPLE_RATE);
        self.position_valid = false;
        self.state = State::Playing;
    }

    /// Space semantics: pause a playing paragraph. Returns false when the
    /// caller should start a fresh session from the cursor instead.
    pub fn toggle(&mut self) -> bool {
        match self.state {
            State::Playing => {
                self.output.pause();
                self.state = State::Paused;
                true
            }
            State::Generating => true,
            State::Idle | State::Paused | State::Finished => false,
        }
    }

    fn position_seconds(&self) -> f64 {
        self.origin_seconds + self.output.position_seconds()
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.state, State::Generating | State::Playing)
    }

    /// Moves the playhead by `seconds`, clamped to the loaded paragraph. A
    /// paused player stays paused; a finished one resumes playing.
    pub fn seek_by(&mut self, seconds: f64) {
        let duration = self.timeline.duration_seconds();
        if duration <= 0.0 {
            return;
        }

        let was_paused = self.state == State::Paused;
        let current = match self.state {
            State::Playing | State::Paused if self.position_valid => self.position_seconds(),
            State::Playing | State::Paused => self.origin_seconds,
            State::Finished => duration,
            State::Idle | State::Generating => return,
        };

        self.begin(seek_target(current, seconds, duration));
        if was_paused && self.state == State::Playing {
            self.output.pause();
            self.state = State::Paused;
        }
    }

    fn cancel_pending(&mut self) {
        for (_, job) in self.pending.drain(..) {
            job.cancel();
        }
    }

    /// The spoken paragraph and word. While generating, the paragraph is known
    /// but no word is highlighted yet.
    pub fn highlight(&self) -> Option<PlaybackPosition> {
        match self.state {
            State::Generating => self.paragraph.map(|paragraph| PlaybackPosition {
                paragraph,
                source: 0..0,
            }),
            State::Playing | State::Paused if self.position_valid => {
                self.timeline.position_at(self.position_seconds())
            }
            State::Playing | State::Paused => self.timeline.position_at(self.origin_seconds),
            State::Finished => self.timeline.position_at(self.timeline.duration_seconds()),
            State::Idle => None,
        }
    }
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

fn sample_offset(origin_seconds: f64, sample_count: usize) -> usize {
    ((origin_seconds.max(0.0) * f64::from(SAMPLE_RATE)).round() as usize)
        .min(sample_count.saturating_sub(1))
}

fn seek_target(current_seconds: f64, delta_seconds: f64, duration: f64) -> f64 {
    (current_seconds + delta_seconds).clamp(0.0, duration)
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
    fn seek_targets_clamp_to_the_loaded_paragraph() {
        assert_eq!(seek_target(5.0, 10.0, 12.0), 12.0);
        assert_eq!(seek_target(2.0, -10.0, 12.0), 0.0);
        assert_eq!(seek_target(2.0, 10.0, 12.0), 12.0);
        assert_eq!(seek_target(2.0, 3.0, 12.0), 5.0);
    }

    #[test]
    fn sample_offsets_round_and_stay_inside_the_buffer() {
        assert_eq!(sample_offset(0.0, 24_000), 0);
        assert_eq!(sample_offset(0.5, 24_000), 12_000);
        assert_eq!(sample_offset(99.0, 24_000), 23_999);
        assert_eq!(sample_offset(0.0, 0), 0);
    }
}
