# 24: ONNX Runtime CPU synthesis smoke

Type: task

**What to build:** Load the Kokoro model on CPU and synthesize a fixed input into a waveform with duration output.

**Blocked by:** 23 (Kokoro model and voice download)

**Status:** ready-for-agent

- [ ] The model loads through the ONNX Runtime adapter on CPU.
- [ ] A fixed input returns a waveform and per-token or per-phoneme durations.
- [ ] f32 is the baseline precision.
- [ ] Asset verification runs before model load.
