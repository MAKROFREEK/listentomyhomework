# 22: audio output queue with prebuffer

Type: task

**What to build:** Play decoded PCM through a dedicated output thread with play, pause, and a 400 ms start buffer.

**Blocked by:** 13 (egui application shell)

**Status:** ready-for-agent

- [ ] A fixture WAV plays through the output thread.
- [ ] Playback starts only after 400 ms of decoded audio is buffered.
- [ ] Pause and resume work without a device reset.
- [ ] An underrun does not crash the app.
