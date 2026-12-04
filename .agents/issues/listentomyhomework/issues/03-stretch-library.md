# 03: pitch-preserving speed stretcher

Type: research

**What to build:** Establish how pitch-preserved speed control will be implemented.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Available Rust bindings or alternatives to signalsmith-stretch are compared.
- [x] Pitch preservation and CPU cost are demonstrated or their risk is documented.
- [x] A chosen path and fallback are recorded under `## Answer` in this ticket.

## Answer

Decision: for v1 use **Kokoro's built-in `speed` input** at synthesis time,
with **`wsola` 0.3.0** as the fallback if post-decode stretching is ever needed.

Kokoro's speed input scales the duration frames before the vocoder runs. It
changes speech length without changing the waveform's pitch, needs no extra
crate, and is already wired: `SynthesisRequest.speed` reaches the model, and
`speed_percent` is part of `tts::CacheKey`. Each speed therefore has its own
cached audio. The risk is quality at the extremes; the v1 UI clamps to
0.5x–2.0x in 0.25 steps, which is the range the duration predictor is normally
used in. The real-model pitch check needs the Kokoro assets and an output
device, so it is a manual step in ticket 31 rather than an automated one here.

Alternatives measured on this machine (Intel i7-9700K, release build, 24 kHz
mono, 10 s 200 Hz tone, same buffer stretched at five tempos):

| Path | License | Output pitch | CPU per 10 s | Build cost |
|---|---|---|---|---|
| Kokoro `speed` | model Apache-2.0 | unchanged by construction | no extra DSP | none beyond `ort` |
| `wsola` 0.3.0 | MIT | 199.8–200.0 Hz | 59–163 ms (0.6–1.6% realtime) | pure Rust, no C |
| `signalsmith-stretch` 0.1.3 | MIT wrapper | 199.8–200.0 Hz | 23–63 ms (0.2–0.6% realtime) | C++14 + bindgen/libclang + native library |

`signalsmith-stretch` sounds better on music and is faster, but it adds a C++
toolchain, libclang, a bundled native library, and 60 ms input/output latency
(1440 frames at 24 kHz). `wsola` is pure Rust, good on speech, and has no
packaging cost. Neither is needed for v1 because Kokoro already takes a speed
input.

Fallback trigger: if Kokoro speed quality is poor at 0.5x or 2.0x in the manual
check, add `wsola` 0.3.0 over decoded PCM. Keep the cache key speed component
either way; stretched audio must not be reused across speeds.

Reproduce the measurements with `wsola::stretch` and
`signalsmith_stretch::Stretch::preset_default(1, 24_000)` as used above.
