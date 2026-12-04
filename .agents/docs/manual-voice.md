# Manual: voice selection

Use this script to check the voice menu, the default blend, single-voice
overrides, and custom blend strings. The default blend needs the eight pinned
Kokoro voice packs from ticket 23.

1. Launch the app with no saved settings. The playbar reads
   `Voice: Default blend`.
2. Open the voice menu. The header reads
   `Active: Default blend (eight voices)`, followed by the default blend and
   these eight voices: `af_alloy`, `af_heart`, `af_sarah`, `am_eric`,
   `am_fenrir`, `am_liam`, `am_michael`, `am_onyx`.
3. Open a document and press `space`. The first block synthesizes with the
   eight-voice blend. The waveform is stable across repeats because the exact
   blend string is in the cache key.
4. Choose `am_onyx` while audio is playing. Playback restarts at the spoken word
   under the new voice. The menu now reads `Voice: am_onyx` and marks
   `am_onyx` active.
5. Enter `af_heart(0.5)+am_onyx(0.5)` in `Custom blend` and press
   `Apply blend`. The menu reads `Voice: Custom blend` and
   `Active: af_heart(0.5)+am_onyx(0.5)`. Playback restarts at the spoken word.
6. Enter `af_heart(0)` or `af_heart(` and press `Apply blend`. The app reports
   an invalid voice blend and keeps the previous active voice.
7. Replay a block already heard under the default blend. It is a cache hit.
   Replay the same block under `am_onyx` or the custom blend. Each voice string
   has its own cached audio.

Voice and speed selections last for the current session. Persisting them belongs
to ticket 56.
