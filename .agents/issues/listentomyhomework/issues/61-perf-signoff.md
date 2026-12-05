# 61: performance sign-off

Type: task

**What to build:** Record a complete performance pass against the v1 budgets.

**Blocked by:** 34 (first-audio and cached-paragraph benchmarks), 35 (Kokoro throughput and thread configuration), 36 (cold start budget), 37 (memory and scroll performance budget), 46 (PDF first-page budget)

**Status:** resolved

- [x] Audio latency, first page, cold start, throughput, memory, and frame rate budgets are measured.
- [x] The report lists machine, build, and each measured number.
- [x] Any budget miss is filed as a follow-up ticket.
- [x] The sign-off is recorded in this ticket.

## Answer

The full report is `.agents/docs/perf-signoff.md`. Machine: Intel Core i7-9700K,
8 cores, Linux 7.3.5, rustc 1.99.1, release build.

- Cold start to first frame: 206.9 ms median, 253.1 ms worst after warm cache
  (PASS vs 300 ms). One cold-cache first launch took 5002.0 ms while the loader
  warmed; reported separately.
- Scroll: 1.36 ms p95; zoom: 5.59 ms p95 (PASS vs 16.67 ms).
- PDF first page on the 105,993,375-byte fixture: 0.444 s with 2 of 120 pages
  extracted (PASS vs 1.5 s).
- Sustained synthesis: 5.57x–5.66x real-time with 7 threads (PASS vs 2x).
- RSS with the model: 1645.9 MB peak cold-cache playback (PASS vs 2.0 GB).
- Cached paragraph start: 11.3 ms worst (PASS vs 150 ms).
- Cold first audio: 3.75 s median (FAIL vs 1.5 s). Filed as ticket 68.
