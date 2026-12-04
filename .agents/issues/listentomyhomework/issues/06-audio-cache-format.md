# 06: audio cache format choice

Type: prototype

**What to build:** Measure the trade-offs between FLAC, WAV, and Opus for 24 kHz mono cache blocks.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Encode and decode CPU cost and file size are measured on representative blocks.
- [x] The effect on the 400 ms prebuffer requirement is noted.
- [x] A format decision is recorded under `## Answer` in this ticket.

## Answer

Decision: **FLAC, 24 kHz mono, compression level 5**.

Measurements used two speech blocks rendered by `espeak-ng`, resampled to 24 kHz mono, then encoded with ffmpeg: PCM s16le WAV, FLAC level 5, and Opus 32 kbit/s VBR. CPU times are medians of five runs from ffmpeg's `-benchmark` output on this machine.

| Block | Format | Size | Bitrate | Encode CPU | Decode CPU |
|---|---|---:|---:|---:|---:|
| 5 s | WAV | 240 KB | 384 kbit/s | 2 ms | 2 ms |
| 5 s | FLAC | 129 KB | 207 kbit/s | 4 ms | 4 ms |
| 5 s | Opus | 20 KB | 33 kbit/s | 53 ms | 12 ms |
| 21 s | WAV | 1.0 MB | 384 kbit/s | 5 ms | 5 ms |
| 21 s | FLAC | 545 KB | 202 kbit/s | 14 ms | 11 ms |
| 21 s | Opus | 87 KB | 32 kbit/s | 221 ms | 48 ms |

FLAC halves the WAV footprint with cheap symmetric encode/decode and keeps audio lossless. Opus is roughly six times smaller than FLAC, but encode cost is about 15 times higher and the format is lossy. WAV is simple but too large for a cache holding many blocks.

Prebuffer impact: all three formats decode far faster than realtime. Producing the first 400 ms costs well under 1 ms of codec CPU even from a 21 s block. The 400 ms start buffer will be dominated by synthesis and disk reads, not by FLAC decoding. FLAC therefore adds no meaningful startup penalty.

Block duration in the cache will typically be shorter than 21 s because blocks are capped at 450 characters, so these numbers are an upper bound for normal TTS blocks.
