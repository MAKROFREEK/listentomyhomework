use std::collections::VecDeque;

pub const PREBUFFER_MS: u32 = 400;

pub struct PlaybackQueue {
    samples: VecDeque<f32>,
    sample_rate: u32,
    channels: u16,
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
                Some(value) => *sample = value,
                None => {
                    self.underrun = true;
                    break;
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.playing = false;
        self.paused = false;
        self.requested = false;
        self.underrun = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;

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
