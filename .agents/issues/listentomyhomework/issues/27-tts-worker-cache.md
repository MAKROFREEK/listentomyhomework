# 27: TTS worker with audio cache integration

Type: task

**What to build:** Generate TTS blocks on a dedicated inference thread and persist them in the audio cache.

**Blocked by:** 21 (audio cache store), 24 (ONNX Runtime CPU synthesis smoke), 25 (English G2P seam)

**Status:** ready-for-agent

- [ ] A cache miss synthesizes a block and writes it to the cache.
- [ ] A second request for the same block is a cache hit.
- [ ] Generation runs on one dedicated inference thread.
- [ ] Cancellation during generation does not corrupt the cache.
