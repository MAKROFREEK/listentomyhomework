# 22: audio output queue with prebuffer

Type: task

**What to build:** Play decoded PCM through a dedicated output thread with play, pause, and a 400 ms start buffer.

**Blocked by:** 13 (egui application shell)

**Status:** resolved

- [x] A fixture WAV plays through the output thread.
- [x] Playback starts only after 400 ms of decoded audio is buffered.
- [x] Pause and resume work without a device reset.
- [x] An underrun does not crash the app.

## Comments

Completed in `a36a3d1`.

`PlaybackQueue` owns the decoded sample buffer, the 400 ms prebuffer threshold, play/pause/resume state, and underrun handling. `fill` writes silence when idle, paused, or starved, so an underrun cannot panic.

`AudioOutput` opens a cpal f32 stream on a dedicated thread. Commands load PCM, play, pause, resume, and clear. Loaded audio is downmixed to mono and linearly resampled to the device rate/channels before entering the queue. Pause and resume only gate the queue; the device stream stays open.

Tests cover the prebuffer threshold, pause/resume with buffered samples, silence on pause, underrun safety, clearing, interleaved channel accounting, and the checked-in WAV fixture. Manual device check: `.agents/docs/manual-audio-output.md` via `cargo run --example play_fixture`.
