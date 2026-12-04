# Manual script: audio output thread

Fixture: `tests/fixtures/audio/tone.wav` (1 s, 24 kHz mono, 16-bit PCM).

This check needs a working audio output device. It is not part of `cargo test`.

## Steps

1. Run:

   ```
   cargo run --example play_fixture
   ```

2. Listen for a 440 Hz tone.
   - The tone plays for about 600 ms.
   - It pauses for about 500 ms.
   - It resumes and finishes after another 600 ms.
3. Let the process exit.

## Pass criteria

- The tone plays through the dedicated audio output thread.
- Pause is audible and resume continues from the same point.
- No device is reopened or reset between pause and resume.
- The process exits without a panic.

## Notes

- The output thread requests f32 samples from the default device.
- The queue waits for 400 ms of decoded audio before playback starts.
- Underruns are covered by the `playback` unit tests; the output callback writes silence instead of panicking.
