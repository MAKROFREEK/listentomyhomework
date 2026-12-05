# 01: af_alloy voice identity and blend assets

Type: research

**What to build:** Confirm that `af_alloy` is the intended Kokoro American English voice and that every voice in the default blend exists and can be pinned.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Voice IDs and asset locations for all eight blend voices are recorded.
- [x] A SHA-256 for each voice asset is recorded.
- [x] The license for each bundled voice asset is noted.
- [x] The finding is recorded under `## Answer` in this ticket.

## Answer

`af_alloy` is the first voice in the v1 default blend and is a Kokoro
American-English female voice pack, so it is the intended default rather than a
placeholder. The eight blend IDs are exactly `af_alloy`, `af_heart`,
`af_sarah`, `am_eric`, `am_fenrir`, `am_liam`, `am_michael`, and `am_onyx`;
`voice::AVAILABLE_VOICES` matches the blend string in `voice::DEFAULT_VOICE_BLEND`.

All voice assets are published in
`richardr1126/Kokoro-82M-OpenReader` under `onnx/voices/` and are pinned in
`src/model_assets.rs` by URL, byte size, and SHA-256. Every voice pack is
522,240 bytes.

| Voice | Asset | SHA-256 |
| --- | --- | --- |
| `af_alloy` | `onnx/voices/af_alloy.bin` | `c4a6b876047fd7fb472edf4ebd63cfac7c3b958a7cae7c106e8f038ca6308c45` |
| `af_heart` | `onnx/voices/af_heart.bin` | `d583ccff3cdca2f7fae535cb998ac07e9fcb90f09737b9a41fa2734ec44a8f0b` |
| `af_sarah` | `onnx/voices/af_sarah.bin` | `4409fbc125afabacc615d94db5398d847006a737b0247d6892b7a9a0007a2f0a` |
| `am_eric` | `onnx/voices/am_eric.bin` | `e8b5be17edd1e3636901ce7598baafe2dc8dd8ff707a0c23bf9e461add7e2832` |
| `am_fenrir` | `onnx/voices/am_fenrir.bin` | `c27989f741f7ee34d273a39d8a595cc0837d35f5ced9a29b7cc162614616df43` |
| `am_liam` | `onnx/voices/am_liam.bin` | `52403be32fd047c6a44517cb0bcd6b134f2a18baa73e70ef41651e0eab921ade` |
| `am_michael` | `onnx/voices/am_michael.bin` | `1d1f21dd8da39c30705cd4c75d039d265e9bc4a2a93ed09bc9e1b1225eb95ba1` |
| `am_onyx` | `onnx/voices/am_onyx.bin` | `da5d135b424164916d75a68ffb4c2abce3d7d5ccc82dd1ee6cf447ce286145e6` |

License: the asset repository and each voice pack are distributed under
Apache-2.0 (`MODEL_LICENSE`); the upstream license is linked from the About and
Model settings windows. The model download verifies every SHA-256 before the
asset is used.
