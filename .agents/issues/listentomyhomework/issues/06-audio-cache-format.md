# 06: audio cache format choice

Type: prototype

**What to build:** Measure the trade-offs between FLAC, WAV, and Opus for 24 kHz mono cache blocks.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Encode and decode CPU cost and file size are measured on representative blocks.
- [ ] The effect on the 400 ms prebuffer requirement is noted.
- [ ] A format decision is recorded under `## Answer` in this ticket.
