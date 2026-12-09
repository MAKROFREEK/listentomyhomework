//! Manual performance harness for ticket 37.
//!
//! Enabled only when `LISTENTOMYHOMEWORK_PERF_DOC` points at a document. The
//! app opens that document, drives a scripted scroll and zoom sequence, then
//! optionally loads the Kokoro model to sample steady-state RSS.

use std::path::{Path, PathBuf};
use std::time::Duration;

const DOC_ENV: &str = "LISTENTOMYHOMEWORK_PERF_DOC";
const PLAY_ENV: &str = "LISTENTOMYHOMEWORK_PERF_PLAY";
const FRAMES_ENV: &str = "LISTENTOMYHOMEWORK_PERF_FRAMES";
const MODEL_FRAMES_ENV: &str = "LISTENTOMYHOMEWORK_PERF_MODEL_FRAMES";

const WARMUP_FRAMES: u32 = 20;
const DEFAULT_FRAMES: u32 = 180;
const DEFAULT_MODEL_FRAMES: u32 = 180;
const FRAME_BUDGET_MS: f64 = 1_000.0 / 60.0;
const RSS_BUDGET_MB: f64 = 2_000.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Warmup,
    Scroll,
    Zoom,
    Model,
    Done,
}

pub enum PerfAction {
    None,
    Scroll,
    Zoom(bool),
    LoadModel,
}

pub struct PerfRun {
    document: PathBuf,
    play: bool,
    frames: u32,
    model_frames: u32,
    phase: Phase,
    frame: u32,
    samples: Vec<f64>,
    model_requested: bool,
    model_ready: bool,
    model_failed: bool,
    model_loaded_frames: u32,
    rss_peak_mb: f64,
    rss_last_mb: f64,
}

impl PerfRun {
    pub fn from_env() -> Option<Self> {
        let document = std::env::var_os(DOC_ENV).map(PathBuf::from)?;
        let play = std::env::var_os(PLAY_ENV).is_some_and(|value| value != "0");
        let frames = env_u32(FRAMES_ENV).unwrap_or(DEFAULT_FRAMES).max(1);
        let model_frames = env_u32(MODEL_FRAMES_ENV)
            .unwrap_or(DEFAULT_MODEL_FRAMES)
            .max(1);

        Some(Self {
            document,
            play,
            frames,
            model_frames,
            phase: Phase::Warmup,
            frame: 0,
            samples: Vec::with_capacity(frames as usize),
            model_requested: false,
            model_ready: false,
            model_failed: false,
            model_loaded_frames: 0,
            rss_peak_mb: 0.0,
            rss_last_mb: 0.0,
        })
    }

    pub fn document(&self) -> &Path {
        &self.document
    }

    /// Called once per frame before the UI is built.
    pub fn begin_frame(&mut self) -> PerfAction {
        match self.phase {
            Phase::Scroll => PerfAction::Scroll,
            Phase::Zoom => PerfAction::Zoom((self.frame / 15).is_multiple_of(2)),
            Phase::Model if !self.model_requested => {
                self.model_requested = true;
                PerfAction::LoadModel
            }
            Phase::Model => PerfAction::None,
            Phase::Warmup | Phase::Done => PerfAction::None,
        }
    }

    pub fn model_ready(&mut self, ready: bool) {
        self.model_ready = ready;
        if ready {
            println!("perf model: loaded");
        } else {
            self.model_failed = true;
            println!("perf model: FAILED to load");
        }
    }

    /// Called once per frame after the UI is built. Returns true on the final
    /// frame, when the process should close.
    pub fn end_frame(&mut self, elapsed: Duration) -> bool {
        self.frame += 1;

        match self.phase {
            Phase::Model => {
                if self.model_ready {
                    self.rss_last_mb = resident_mb().unwrap_or(0.0);
                    self.rss_peak_mb = self.rss_peak_mb.max(self.rss_last_mb);
                    self.model_loaded_frames += 1;
                }
            }
            Phase::Warmup => {}
            Phase::Scroll | Phase::Zoom => {
                self.samples.push(elapsed.as_secs_f64() * 1_000.0);
            }
            Phase::Done => {}
        }

        if self.phase == Phase::Model {
            if self.model_failed || self.model_loaded_frames >= self.phase_frames() {
                return self.finish_phase();
            }
            return false;
        }

        if self.frame < self.phase_frames() {
            return false;
        }

        self.finish_phase()
    }

    fn phase_frames(&self) -> u32 {
        match self.phase {
            Phase::Warmup => WARMUP_FRAMES,
            Phase::Scroll | Phase::Zoom => self.frames,
            Phase::Model => self.model_frames,
            Phase::Done => u32::MAX,
        }
    }

    fn finish_phase(&mut self) -> bool {
        let finished = self.phase;
        self.frame = 0;

        match finished {
            Phase::Warmup => {
                self.phase = Phase::Scroll;
                false
            }
            Phase::Scroll => {
                print_samples("scroll", &self.samples, FRAME_BUDGET_MS);
                self.samples.clear();
                self.phase = Phase::Zoom;
                false
            }
            Phase::Zoom => {
                print_samples("zoom", &self.samples, FRAME_BUDGET_MS);
                self.samples.clear();
                self.phase = if self.play { Phase::Model } else { Phase::Done };
                if self.phase == Phase::Done {
                    self.print_summary();
                    true
                } else {
                    false
                }
            }
            Phase::Model => {
                if self.model_failed {
                    println!("perf rss: FAIL (model failed to load)");
                } else if self.model_ready {
                    let verdict = if self.rss_peak_mb < RSS_BUDGET_MB {
                        "PASS"
                    } else {
                        "FAIL"
                    };
                    println!(
                        "perf rss: peak={:.1} MB last={:.1} MB budget<{:.0} MB {}",
                        self.rss_peak_mb, self.rss_last_mb, RSS_BUDGET_MB, verdict
                    );
                } else {
                    println!("perf rss: SKIP (model not loaded)");
                }
                self.phase = Phase::Done;
                self.print_summary();
                true
            }
            Phase::Done => true,
        }
    }

    fn print_summary(&self) {
        println!(
            "perf done: document={} frames_per_phase={} model_loaded={}",
            self.document.display(),
            self.frames,
            self.model_ready
        );
    }
}

fn print_samples(name: &str, samples: &[f64], budget_ms: f64) {
    if samples.is_empty() {
        println!("perf {name}: no samples");
        return;
    }

    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    let p95 = sorted[((sorted.len() as f64 * 0.95).ceil() as usize - 1).min(sorted.len() - 1)];
    let max = sorted[sorted.len() - 1];
    let verdict = if p95 <= budget_ms { "PASS" } else { "FAIL" };

    println!(
        "perf {name}: frames={} median={median:.2} ms p95={p95:.2} ms max={max:.2} ms budget<={budget_ms:.2} ms {verdict}",
        sorted.len()
    );
}

fn env_u32(name: &str) -> Option<u32> {
    std::env::var(name).ok()?.parse().ok()
}

/// Current resident set size in MiB from `/proc/self/status`.
pub fn resident_mb() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    let kilobytes: f64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kilobytes / 1024.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let mut sorted = [1.0, 2.0, 3.0, 4.0, 5.0];
        sorted.sort_by(f64::total_cmp);
        let p95 = sorted[((sorted.len() as f64 * 0.95).ceil() as usize - 1).min(sorted.len() - 1)];
        assert_eq!(p95, 5.0);
    }

    #[test]
    fn resident_memory_is_plausible() {
        let rss = resident_mb().expect("/proc/self/status must expose VmRSS on Linux");
        assert!(rss > 0.0);
    }
}
