use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::playback::PlaybackQueue;

#[derive(Debug)]
pub enum AudioOutputError {
    NoOutputDevice,
    UnsupportedSampleFormat,
    Config(cpal::Error),
    Build(cpal::Error),
    ThreadGone,
}

impl fmt::Display for AudioOutputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoOutputDevice => write!(formatter, "No audio output device is available"),
            Self::UnsupportedSampleFormat => {
                write!(
                    formatter,
                    "The audio output device does not support f32 samples"
                )
            }
            Self::Config(error) => write!(formatter, "Cannot configure audio output: {error}"),
            Self::Build(error) => {
                write!(formatter, "Cannot build the audio output stream: {error}")
            }
            Self::ThreadGone => write!(formatter, "The audio output thread stopped"),
        }
    }
}

impl std::error::Error for AudioOutputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(error) | Self::Build(error) => Some(error),
            _ => None,
        }
    }
}

pub struct AudioOutput {
    commands: Sender<Command>,
    queue: Arc<Mutex<PlaybackQueue>>,
    volume: Arc<AtomicU32>,
    thread: Option<JoinHandle<()>>,
}

/// Time the gain takes to cover about 63% of the distance to its target.
const GAIN_RAMP_SECONDS: f32 = 0.015;

/// One-pole gain ramp toward a target amplitude. The target is set as volume
/// (0.0–1.0 of the slider) and converted with the perceptual square curve.
struct GainRamp {
    current: f32,
    target: f32,
    coefficient: f32,
}

impl GainRamp {
    fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1) as f32;
        Self {
            current: 0.0,
            target: 0.0,
            coefficient: (1.0 - (-1.0 / (GAIN_RAMP_SECONDS * sample_rate)).exp()).clamp(0.0, 1.0),
        }
    }

    fn set_target(&mut self, amplitude: f32) {
        self.target = amplitude;
    }

    fn next_sample(&mut self) -> f32 {
        self.current += (self.target - self.current) * self.coefficient;
        self.current
    }
}

/// Perceptual slider position to gain amplitude; half the slider is a quarter
/// of the amplitude.
fn volume_to_amplitude(volume: f32) -> f32 {
    let volume = volume.clamp(0.0, 1.0);
    volume * volume
}

enum Command {
    Load {
        samples: Vec<f32>,
        sample_rate: u32,
        channels: u16,
    },
    Play,
    Start,
    Pause,
    Resume,
    Clear,
    Shutdown,
}

impl AudioOutput {
    pub fn open() -> Result<Self, AudioOutputError> {
        let (commands, receiver) = mpsc::channel();
        let (ready_sender, ready_receiver) = mpsc::channel();
        let thread = thread::spawn(move || run_output_thread(receiver, ready_sender));

        match ready_receiver.recv() {
            Ok(Ok(opened)) => Ok(Self {
                volume: opened.volume,
                commands,
                queue: opened.queue,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => {
                let _ = thread.join();
                Err(AudioOutputError::ThreadGone)
            }
        }
    }

    pub fn load(&self, samples: Vec<f32>, sample_rate: u32, channels: u16) {
        let _ = self.commands.send(Command::Load {
            samples,
            sample_rate,
            channels,
        });
    }

    pub fn play(&self) {
        let _ = self.commands.send(Command::Play);
    }

    /// Starts without waiting for the 400 ms prebuffer. The caller has already
    /// loaded the whole clip, so no more audio will arrive.
    pub fn start(&self) {
        let _ = self.commands.send(Command::Start);
    }

    pub fn pause(&self) {
        let _ = self.commands.send(Command::Pause);
    }

    pub fn resume(&self) {
        let _ = self.commands.send(Command::Resume);
    }

    pub fn clear(&self) {
        let _ = self.commands.send(Command::Clear);
    }

    /// Sets the output gain. Takes effect on the next audio block; no restart,
    /// no lock, no cache invalidation.
    pub fn set_volume(&self, volume: f32) {
        let amplitude = volume_to_amplitude(volume);
        self.volume.store(amplitude.to_bits(), Ordering::Relaxed);
    }

    /// Seconds of audio actually played since the last clear. Pauses and
    /// starvation do not advance it.
    pub fn position_seconds(&self) -> f64 {
        self.queue
            .lock()
            .map(|queue| queue.position_seconds())
            .unwrap_or(0.0)
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run_output_thread(commands: Receiver<Command>, ready: Sender<Result<Opened, AudioOutputError>>) {
    let StreamSetup {
        queue,
        stream,
        volume,
    } = match open_stream() {
        Ok(setup) => setup,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };

    let _ = ready.send(Ok(Opened {
        queue: Arc::clone(&queue),
        volume: Arc::clone(&volume),
    }));

    while let Ok(command) = commands.recv() {
        match command {
            Command::Load {
                samples,
                sample_rate,
                channels,
            } => {
                let converted = convert(
                    &samples,
                    sample_rate,
                    channels,
                    stream.sample_rate,
                    stream.channels,
                );
                if let Ok(mut queue) = queue.lock() {
                    queue.push(&converted);
                }
            }
            Command::Play => {
                if let Ok(mut queue) = queue.lock() {
                    queue.play();
                }
            }
            Command::Start => {
                if let Ok(mut queue) = queue.lock() {
                    queue.start();
                }
            }
            Command::Pause => {
                if let Ok(mut queue) = queue.lock() {
                    queue.pause();
                }
            }
            Command::Resume => {
                if let Ok(mut queue) = queue.lock() {
                    queue.resume();
                }
            }
            Command::Clear => {
                if let Ok(mut queue) = queue.lock() {
                    queue.clear();
                }
            }
            Command::Shutdown => break,
        }
    }

    drop(stream.stream);
}

struct StreamSetup {
    queue: Arc<Mutex<PlaybackQueue>>,
    stream: StreamHandle,
    volume: Arc<AtomicU32>,
}

/// The handles the output thread hands back to the owning `AudioOutput`.
struct Opened {
    queue: Arc<Mutex<PlaybackQueue>>,
    volume: Arc<AtomicU32>,
}

struct StreamHandle {
    stream: cpal::Stream,
    sample_rate: u32,
    channels: u16,
}

fn open_stream() -> Result<StreamSetup, AudioOutputError> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or(AudioOutputError::NoOutputDevice)?;

    let default = device
        .default_output_config()
        .map_err(AudioOutputError::Config)?;
    let supported = if default.sample_format() == cpal::SampleFormat::F32 {
        default
    } else {
        device
            .supported_output_configs()
            .map_err(AudioOutputError::Config)?
            .find(|range| range.sample_format() == cpal::SampleFormat::F32)
            .map(|range| range.with_max_sample_rate())
            .ok_or(AudioOutputError::UnsupportedSampleFormat)?
    };
    let config = supported.config();
    let queue = Arc::new(Mutex::new(PlaybackQueue::new(
        config.sample_rate,
        config.channels,
    )));
    let callback_queue = Arc::clone(&queue);
    let gain = Arc::new(AtomicU32::new(0.0f32.to_bits()));
    let callback_gain = Arc::clone(&gain);
    let mut ramp = GainRamp::new(config.sample_rate);

    let stream = device
        .build_output_stream::<f32, _, _>(
            config,
            move |output: &mut [f32], _| {
                if let Ok(mut queue) = callback_queue.lock() {
                    queue.fill(output);
                }
                ramp.set_target(f32::from_bits(callback_gain.load(Ordering::Relaxed)));
                for sample in output.iter_mut() {
                    *sample *= ramp.next_sample();
                }
            },
            |_error| {},
            None,
        )
        .map_err(AudioOutputError::Build)?;
    stream.play().map_err(AudioOutputError::Build)?;

    Ok(StreamSetup {
        queue,
        volume: gain,
        stream: StreamHandle {
            stream,
            sample_rate: config.sample_rate,
            channels: config.channels,
        },
    })
}

fn convert(
    samples: &[f32],
    sample_rate: u32,
    channels: u16,
    device_rate: u32,
    device_channels: u16,
) -> Vec<f32> {
    let sample_rate = sample_rate.max(1);
    let channels = channels.max(1);
    let device_rate = device_rate.max(1);
    let device_channels = device_channels.max(1);

    let mono: Vec<f32> = if channels == 1 {
        samples.to_vec()
    } else {
        samples
            .chunks_exact(usize::from(channels))
            .map(|frame| frame.iter().copied().sum::<f32>() / f32::from(channels))
            .collect()
    };

    let frames =
        (mono.len() as u64 * u64::from(device_rate) / u64::from(sample_rate)).max(1) as usize;
    let mut output = Vec::with_capacity(frames * usize::from(device_channels));

    for frame in 0..frames {
        let position = frame as f64 * f64::from(sample_rate) / f64::from(device_rate);
        let left = position.floor() as usize;
        let fraction = (position - left as f64) as f32;
        let start = mono.get(left).copied().unwrap_or(0.0);
        let end = mono.get(left + 1).copied().unwrap_or(start);
        let value = start + (end - start) * fraction;

        for _ in 0..device_channels {
            output.push(value);
        }
    }

    output
}

#[cfg(test)]
mod tests {
    use super::{GainRamp, volume_to_amplitude};

    #[test]
    fn volume_curve_squares_the_slider() {
        assert_eq!(volume_to_amplitude(0.0), 0.0);
        assert_eq!(volume_to_amplitude(1.0), 1.0);
        assert!((volume_to_amplitude(0.5) - 0.25).abs() < f32::EPSILON);
        assert!(volume_to_amplitude(0.25) < volume_to_amplitude(0.5));
        assert!(volume_to_amplitude(0.5) < volume_to_amplitude(0.75));
    }

    #[test]
    fn volume_curve_clamps_out_of_range_values() {
        assert_eq!(volume_to_amplitude(-0.5), 0.0);
        assert_eq!(volume_to_amplitude(2.0), 1.0);
    }

    #[test]
    fn gain_ramp_settles_on_the_target_within_a_few_time_constants() {
        let rate = 48_000;
        let mut ramp = GainRamp::new(rate);
        ramp.set_target(1.0);
        // Three time constants of 15 ms is about 45 ms, where the ramp should
        // be at least 95% of the way there.
        for _ in 0..(rate as f32 * 0.045) as usize {
            ramp.next_sample();
        }
        assert!(ramp.current >= 0.95, "gain only reached {}", ramp.current);
        assert!(ramp.current <= 1.0);
    }

    #[test]
    fn gain_ramp_starts_silent_and_rises_toward_a_raised_target() {
        let rate = 48_000;
        let mut ramp = GainRamp::new(rate);
        assert_eq!(ramp.next_sample(), 0.0);

        ramp.set_target(0.25);
        let first = ramp.next_sample();
        assert!(first > 0.0 && first < 0.25);
        for _ in 0..rate as usize {
            ramp.next_sample();
        }
        assert!((ramp.current - 0.25).abs() < 1e-4);
    }

    #[test]
    fn gain_ramp_falls_toward_zero_without_underflowing() {
        let rate = 48_000;
        let mut ramp = GainRamp::new(rate);
        ramp.set_target(1.0);
        for _ in 0..rate as usize {
            ramp.next_sample();
        }
        ramp.set_target(0.0);
        // Six time constants (about 90 ms) puts the gain under 1% of the start.
        for _ in 0..(rate as f32 * 0.1) as usize {
            ramp.next_sample();
        }
        assert!(
            (0.0..0.01).contains(&ramp.current),
            "gain stuck at {}",
            ramp.current
        );
    }
}
