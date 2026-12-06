# Manual: voice selection

Ticket 69 moves voice selection into **Settings > Playback**. Use this script to
check the default blend, single-voice overrides, and custom blend strings. The
default blend needs the eight pinned Kokoro voice packs from ticket 23.

1. Launch the app with no saved settings and open Settings > Playback.
   - The voice list marks `Default` and the `Active:` line reads `Default`.
   - The default blend is followed by these eight voices: `af_alloy`,
     `af_heart`, `af_sarah`, `am_eric`, `am_fenrir`, `am_liam`,
     `am_michael`, `am_onyx`.
2. Open a document and press `space`. The first block synthesizes with the
   eight-voice blend. The waveform is stable across repeats because the exact
   blend string is in the cache key.
3. Choose `am_onyx` while audio is playing. Playback restarts at the spoken word
   under the new voice. The list marks `am_onyx` and the `Active:` line reads
   `am_onyx`.
4. Enter `af_heart(0.5)+am_onyx(0.5)` in `Custom blend` and press
   `Apply blend`. The `Active:` line reads `af_heart(0.5)+am_onyx(0.5)`.
   Playback restarts at the spoken word.
5. Enter `af_heart(0)` or `af_heart(` and press `Apply blend`. The app reports
   an invalid voice blend and keeps the previous active voice.
6. Replay a block already heard under the default blend. It is a cache hit.
   Replay the same block under `am_onyx` or the custom blend. Each voice string
   has its own cached audio.

The transport bar has no voice control; Settings > Playback is the only voice
selector in the app.
