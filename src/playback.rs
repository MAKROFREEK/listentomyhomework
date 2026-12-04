use std::collections::VecDeque;

use crate::timing::TimedWord;

pub const PREBUFFER_MS: u32 = 400;

pub struct PlaybackQueue {
    samples: VecDeque<f32>,
    sample_rate: u32,
    channels: u16,
    consumed_samples: u64,
    playing: bool,
    paused: bool,
    requested: bool,
    underrun: bool,
}

impl PlaybackQueue {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        Self {
            samples: VecDeque::new(),
            sample_rate: sample_rate.max(1),
            channels: channels.max(1),
            consumed_samples: 0,
            playing: false,
            paused: false,
            requested: false,
            underrun: false,
        }
    }

    pub fn push(&mut self, samples: &[f32]) {
        self.samples.extend(samples.iter().copied());

        if self.requested && !self.playing {
            self.playing = self.can_start();
        }
    }

    pub fn buffered_ms(&self) -> u32 {
        let frames = self.samples.len() / usize::from(self.channels);
        (frames as u64 * 1_000 / u64::from(self.sample_rate)) as u32
    }

    /// Output time consumed since the queue was cleared. It advances only for
    /// samples actually played, so pauses and starvation do not move it.
    pub fn position_seconds(&self) -> f64 {
        self.consumed_samples as f64 / f64::from(self.channels) / f64::from(self.sample_rate)
    }

    pub fn can_start(&self) -> bool {
        self.buffered_ms() >= PREBUFFER_MS
    }

    pub fn play(&mut self) {
        self.requested = true;
        self.paused = false;

        if self.can_start() {
            self.playing = true;
        }
    }

    /// Starts even when the whole clip is shorter than the prebuffer. Used when
    /// no more audio will arrive and waiting would never start playback.
    pub fn start(&mut self) {
        self.requested = true;
        self.paused = false;
        self.playing = true;
    }

    pub fn pause(&mut self) {
        if self.playing {
            self.paused = true;
        }
    }

    pub fn resume(&mut self) {
        if self.playing && self.paused {
            self.paused = false;
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing && !self.paused
    }

    pub fn is_paused(&self) -> bool {
        self.playing && self.paused
    }

    pub fn has_underrun(&self) -> bool {
        self.underrun
    }

    pub fn fill(&mut self, output: &mut [f32]) {
        output.fill(0.0);

        if !self.is_playing() {
            return;
        }

        for sample in output.iter_mut() {
            match self.samples.pop_front() {
                Some(value) => {
                    *sample = value;
                    self.consumed_samples += 1;
                }
                None => {
                    self.underrun = true;
                    break;
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.consumed_samples = 0;
        self.playing = false;
        self.paused = false;
        self.requested = false;
        self.underrun = false;
    }
}

/// The spoken position at a moment: the playback visual paragraph and the
/// character range of the spoken word in that paragraph's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackPosition {
    pub paragraph: usize,
    pub source: std::ops::Range<usize>,
}

/// Concatenated TTS block timing for a continuous playback session. Each
/// TTS block's word times are block-relative samples; the timeline turns them
/// into global seconds so a queue position can select the spoken word.
#[derive(Default)]
pub struct Timeline {
    blocks: Vec<TimelineBlock>,
}

struct TimelineBlock {
    paragraph: usize,
    end: f64,
    words: Vec<WordTime>,
}

struct WordTime {
    start: f64,
    end: f64,
    source: std::ops::Range<usize>,
}

impl Timeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn duration_seconds(&self) -> f64 {
        self.blocks.last().map_or(0.0, |block| block.end)
    }

    /// Appends one block. Its words keep their block-relative sample offsets;
    /// `duration_seconds` is the length of the decoded block audio.
    pub fn push(&mut self, paragraph: usize, timing: &[TimedWord], duration_seconds: f64) {
        let start = self.duration_seconds();
        let words: Vec<WordTime> = timing
            .iter()
            .map(|word| WordTime {
                start: start + word.start_seconds(),
                end: start + word.end_seconds(),
                source: word.source.clone(),
            })
            .collect();
        let audio_end = start + duration_seconds.max(0.0);
        let word_end = words.last().map_or(start, |word| word.end);
        let end = audio_end.max(word_end);

        self.blocks.push(TimelineBlock {
            paragraph,
            end,
            words,
        });
    }

    /// Start time of the first word in `paragraph` that ends after `source`.
    /// Used to start playback at a clicked or cursor word.
    pub fn time_at_source(&self, paragraph: usize, source: usize) -> Option<f64> {
        self.blocks
            .iter()
            .filter(|block| block.paragraph == paragraph)
            .flat_map(|block| block.words.iter())
            .find(|word| word.source.end > source)
            .map(|word| word.start)
    }

    /// The paragraph and word at `seconds`. Gaps between words hold the
    /// previous word; a position past the end holds the last word.
    pub fn position_at(&self, seconds: f64) -> Option<PlaybackPosition> {
        if self.blocks.is_empty() {
            return None;
        }

        let index = self
            .blocks
            .partition_point(|block| block.end <= seconds)
            .min(self.blocks.len() - 1);
        let block = &self.blocks[index];
        if block.words.is_empty() {
            return None;
        }

        let word = block
            .words
            .partition_point(|word| word.start <= seconds)
            .saturating_sub(1)
            .min(block.words.len() - 1);

        Some(PlaybackPosition {
            paragraph: block.paragraph,
            source: block.words[word].source.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Range;

    const RATE: u32 = 1_000;

    fn timed_word(
        word: &str,
        start_sample: usize,
        end_sample: usize,
        source: Range<usize>,
    ) -> TimedWord {
        TimedWord {
            word: word.to_owned(),
            start_sample,
            end_sample,
            source,
        }
    }

    fn two_block_timeline() -> Timeline {
        let mut timeline = Timeline::new();
        timeline.push(
            0,
            &[
                timed_word("Hello", 0, 2_400, 0..5),
                timed_word("world", 4_800, 9_600, 6..11),
            ],
            0.5,
        );
        timeline.push(
            3,
            &[
                timed_word("Again.", 0, 2_400, 0..6),
                timed_word("now.", 4_800, 7_200, 7..11),
            ],
            0.5,
        );
        timeline
    }

    #[test]
    fn timeline_maps_seconds_to_the_spoken_word() {
        let timeline = two_block_timeline();

        assert_eq!(
            timeline.position_at(0.0),
            Some(PlaybackPosition {
                paragraph: 0,
                source: 0..5
            })
        );
        assert_eq!(
            timeline.position_at(0.3),
            Some(PlaybackPosition {
                paragraph: 0,
                source: 6..11
            })
        );
        assert_eq!(
            timeline.position_at(0.55),
            Some(PlaybackPosition {
                paragraph: 3,
                source: 0..6
            })
        );
        assert_eq!(
            timeline.position_at(0.75),
            Some(PlaybackPosition {
                paragraph: 3,
                source: 7..11
            }),
            "second block words are shifted by the block start"
        );
        assert_eq!(
            timeline.position_at(1.2).unwrap().source,
            7..11,
            "past the end holds the last word"
        );
    }

    #[test]
    fn gaps_between_words_hold_the_previous_word() {
        let mut timeline = Timeline::new();
        timeline.push(
            1,
            &[
                timed_word("first", 0, 1_200, 0..5),
                timed_word("second", 4_800, 7_200, 6..12),
            ],
            0.4,
        );

        assert_eq!(timeline.position_at(0.15).unwrap().source, 0..5);
        assert_eq!(timeline.position_at(0.1).unwrap().source, 0..5);
        assert_eq!(timeline.position_at(0.3).unwrap().source, 6..12);
    }

    #[test]
    fn a_source_offset_maps_to_that_words_start_time() {
        let timeline = two_block_timeline();

        assert_eq!(timeline.time_at_source(0, 0), Some(0.0));
        assert_eq!(timeline.time_at_source(0, 6), Some(0.2));
        assert_eq!(timeline.time_at_source(3, 7), Some(0.7));
        assert_eq!(timeline.time_at_source(3, 99), None);
        assert_eq!(timeline.time_at_source(9, 0), None);
    }

    #[test]
    fn an_empty_timeline_has_no_position() {
        assert_eq!(Timeline::new().position_at(0.0), None);
        assert_eq!(Timeline::new().duration_seconds(), 0.0);
    }

    #[test]
    fn block_duration_extends_past_the_last_word() {
        let mut timeline = Timeline::new();
        timeline.push(0, &[timed_word("one", 0, 1_200, 0..3)], 1.5);

        assert!((timeline.duration_seconds() - 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_clip_shorter_than_the_prebuffer_starts_when_complete() {
        let mut queue = PlaybackQueue::new(RATE, 1);
        queue.push(&samples(100));
        queue.start();

        let mut output = vec![1.0; 100];
        queue.fill(&mut output);

        assert_eq!(output, [0.5; 100]);
        assert!((queue.position_seconds() - 0.1).abs() < 1e-9);
    }

    #[test]
    fn queue_position_counts_played_frames_and_resets_on_clear() {
        let mut queue = PlaybackQueue::new(RATE, 1);
        queue.push(&samples(500));
        queue.play();

        let mut output = vec![0.0; 200];
        queue.fill(&mut output);
        assert!((queue.position_seconds() - 0.2).abs() < 1e-9);

        queue.pause();
        let mut output = vec![0.0; 100];
        queue.fill(&mut output);
        assert!((queue.position_seconds() - 0.2).abs() < 1e-9);

        queue.clear();
        assert_eq!(queue.position_seconds(), 0.0);
    }

    fn samples(ms: usize) -> Vec<f32> {
        vec![0.5; ms]
    }

    #[test]
    fn playback_waits_for_the_prebuffer() {
        let mut queue = PlaybackQueue::new(RATE, 1);
        queue.push(&samples(300));
        queue.play();

        assert!(!queue.is_playing());

        queue.push(&samples(100));

        assert!(queue.is_playing());
        assert_eq!(queue.buffered_ms(), 400);
    }

    #[test]
    fn pause_and_resume_keep_buffered_samples() {
        let mut queue = PlaybackQueue::new(RATE, 1);
        queue.push(&samples(500));
        queue.play();
        queue.pause();

        assert!(queue.is_paused());
        assert!(!queue.is_playing());
        assert_eq!(queue.buffered_ms(), 500);

        queue.resume();

        assert!(queue.is_playing());
        assert_eq!(queue.buffered_ms(), 500);
    }

    #[test]
    fn an_underrun_outputs_silence_without_panicking() {
        let mut queue = PlaybackQueue::new(RATE, 1);
        queue.push(&samples(400));
        queue.play();
        let mut output = vec![1.0; 500];

        queue.fill(&mut output);

        assert!(queue.has_underrun());
        assert_eq!(output[..400], [0.5; 400]);
        assert_eq!(output[400..], [0.0; 100]);
    }

    #[test]
    fn filling_while_paused_writes_silence() {
        let mut queue = PlaybackQueue::new(RATE, 1);
        queue.push(&samples(500));
        queue.play();
        queue.pause();
        let mut output = vec![1.0; 100];

        queue.fill(&mut output);

        assert_eq!(output, [0.0; 100]);
        assert!(!queue.has_underrun());
    }

    #[test]
    fn clear_drops_samples_and_playback_state() {
        let mut queue = PlaybackQueue::new(RATE, 1);
        queue.push(&samples(500));
        queue.play();

        queue.clear();

        assert!(!queue.is_playing());
        assert_eq!(queue.buffered_ms(), 0);
        assert!(!queue.can_start());
    }

    #[test]
    fn interleaved_channels_count_frames_for_the_prebuffer() {
        let mut queue = PlaybackQueue::new(RATE, 2);
        queue.push(&vec![0.5; 600]);
        queue.play();

        assert!(!queue.is_playing());

        queue.push(&vec![0.5; 200]);

        assert!(queue.is_playing());
        assert_eq!(queue.buffered_ms(), 400);
    }
}
