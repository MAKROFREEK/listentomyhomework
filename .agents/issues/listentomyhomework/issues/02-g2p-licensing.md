# 02: G2P crate licensing and provenance

Type: research

**What to build:** Choose the English G2P implementation and establish its licensing and provenance requirements.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Candidate crates, including the optimized-kokoro family and the espeak-ng Rust port, are compared.
- [x] License compatibility with GPLv3 is recorded.
- [x] Vendoring, attribution, and isolation requirements are listed.
- [x] The decision is recorded under `## Answer` in this ticket.

## Answer

Candidates compared on 2026-12-03:

| Candidate | Source | License | Verdict |
|---|---|---|---|
| `misaki-rs` 0.11.0 | crates.io | MIT | Chosen |
| `voice-g2p` 0.2.2 | crates.io | MIT | Rejected: espeak-ng fallback needs an external `espeak-ng` binary |
| `kokoro-g2p-en` (optimized-kokoro) | GitHub, `publish = false` | Apache-2.0; its `espeak` and `espeak-ng` crates are GPL-3.0-or-later | Deferred: git-only, 40 MB+ of crates to vendor |
| `espeak-ng` 0.3.0 | crates.io | GPL-3.0-or-later | Rejected as a G2P: returns raw IPA, which still needs Kokoro mapping |
| `kokoro-en` 0.1.5 | crates.io | Apache-2.0 | Rejected: drags in a whole inference stack |

Decision: depend on `misaki-rs = "=0.11.0"` with `default-features = false`. It is the Misaki port Kokoro ships with, parity-tested against Misaki 0.9.4, published on crates.io, self-contained, and has no C or system-library build step once espeak is disabled. Unknown words use a local letter-name fallback instead of espeak, so `cargo test` stays offline and deterministic.

`optimized-kokoro` stays the fallback option if misaki-rs parity gaps appear. Its pure-Rust espeak-ng port is GPL-3.0-or-later and would be compatible, but vendoring its workspace for one language is not justified yet.

Licensing and isolation:

- `misaki-rs` is MIT, compatible with this GPL-3.0-or-later project.
- Its embedded lexicons and tagger data are listed under `THIRD_PARTY_NOTICES.md` (ticket 02 row).
- All G2P use is behind `src/g2p.rs` and the `G2p` trait; no G2P code is linked into ONNX or audio modules.
- No vendored source. Upgrade the pin deliberately and rerun the checked-in fixture outputs when the pin changes.
