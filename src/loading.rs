//! One-slot background load state machine.
//!
//! A load runs on its own thread and reports through a channel. Starting a new
//! load drops the previous receiver, so a stale result can never reach the
//! caller. Results that arrive after the app has moved on are discarded with
//! the receiver.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

/// A finished load. `generation` identifies the `begin` call that produced it.
#[derive(Debug)]
pub struct Completed<T> {
    pub generation: u64,
    pub result: Result<T, String>,
}

/// Owns at most one in-flight background load of `T`.
pub struct Loading<T> {
    generation: u64,
    receiver: Option<Receiver<Result<T, String>>>,
}

impl<T> Default for Loading<T> {
    fn default() -> Self {
        Self {
            generation: 0,
            receiver: None,
        }
    }
}

impl<T: Send + 'static> Loading<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts `load` on a detached thread and returns the new generation.
    /// Supersedes any load already in flight.
    pub fn begin<F>(&mut self, load: F) -> u64
    where
        F: FnOnce() -> Result<T, String> + Send + 'static,
    {
        self.receiver = None;
        self.generation += 1;
        let (sender, receiver) = mpsc::channel();
        // A spawn failure drops the closure and its sender, so the next poll
        // reports the failure through the disconnected receiver.
        let _ = thread::Builder::new()
            .name("ltmh-load".to_owned())
            .spawn(move || {
                let _ = sender.send(load());
            });
        self.receiver = Some(receiver);
        self.generation
    }

    /// Drops the in-flight load and invalidates its generation.
    pub fn cancel(&mut self) {
        self.receiver = None;
        self.generation += 1;
    }

    pub fn is_active(&self) -> bool {
        self.receiver.is_some()
    }

    /// Returns a finished result once, or `None` while the load is still
    /// running. A thread that exits without sending is reported as an error.
    pub fn poll(&mut self) -> Option<Completed<T>> {
        let receiver = self.receiver.as_ref()?;
        match receiver.try_recv() {
            Ok(result) => {
                self.receiver = None;
                Some(Completed {
                    generation: self.generation,
                    result,
                })
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.receiver = None;
                Some(Completed {
                    generation: self.generation,
                    result: Err("The background load stopped unexpectedly.".to_owned()),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait<T: Send + 'static>(loading: &mut Loading<T>) -> Completed<T> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(completed) = loading.poll() {
                return completed;
            }
            assert!(Instant::now() < deadline, "load did not finish");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_running_load_is_active_and_has_no_result_yet() {
        let (release, gate) = mpsc::channel::<()>();
        let mut loading = Loading::new();
        let generation = loading.begin(move || {
            let _ = gate.recv();
            Ok(7usize)
        });

        assert!(loading.is_active());
        assert!(loading.poll().is_none());
        assert_ne!(generation, 0);
        drop(release);
    }

    #[test]
    fn a_finished_load_reports_its_payload_once() {
        let (release, gate) = mpsc::channel::<()>();
        let mut loading = Loading::new();
        let generation = loading.begin(move || {
            let _ = gate.recv();
            Ok(42usize)
        });

        release.send(()).unwrap();
        let completed = wait(&mut loading);

        assert_eq!(completed.generation, generation);
        assert_eq!(completed.result, Ok(42));
        assert!(!loading.is_active());
        assert!(loading.poll().is_none());
    }

    #[test]
    fn a_failed_load_reports_the_error() {
        let mut loading: Loading<usize> = Loading::new();
        loading.begin(|| Err("no audio device".to_owned()));

        let completed = wait(&mut loading);

        assert_eq!(completed.result, Err("no audio device".to_owned()));
        assert!(!loading.is_active());
    }

    #[test]
    fn cancel_discards_the_payload() {
        let (release, gate) = mpsc::channel::<()>();
        let mut loading = Loading::new();
        loading.begin(move || {
            let _ = gate.recv();
            Ok(1usize)
        });

        loading.cancel();
        release.send(()).unwrap();
        thread::sleep(Duration::from_millis(10));

        assert!(!loading.is_active());
        assert!(loading.poll().is_none());
    }

    #[test]
    fn a_new_load_supersedes_the_previous_one() {
        let (release, gate) = mpsc::channel::<()>();
        let mut loading = Loading::new();
        let first = loading.begin(move || {
            let _ = gate.recv();
            Ok(1usize)
        });
        let second = loading.begin(|| Ok(2usize));

        let completed = wait(&mut loading);
        assert_eq!(completed.generation, second);
        assert_eq!(completed.result, Ok(2));
        assert_ne!(first, second);

        release.send(()).unwrap();
        thread::sleep(Duration::from_millis(10));
        assert!(loading.poll().is_none());
    }
}
