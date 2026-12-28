# Manual: abbreviation pauses and possessive joins

Ticket #33 fixes false TTS pauses after abbreviations and curly-possessive
spelling. Fixture: `tests/fixtures/pronunciation/context-edge-cases.txt`.

## Setup

```sh
cargo run --release
```

Open `tests/fixtures/pronunciation/context-edge-cases.txt`.

## Checks

1. Start playback at the first line.
   - `Mr. Smee’s` has no pause after `Mr.`.
   - `Smee’s` sounds like one word ("Smeez"), not `Smee` + pause + `s`.
2. Continue through the lines.
   - `Mrs.`, `Ms.`, `Dr.`, `Prof.`, `Rev.` stay with the following name.
   - `J. M. Barrie`, `A. A. Milne`, `St. Clair`, and `Mt. Hood` stay intact.
3. Check the possessive/contraction parity line.
   - `It’s James’s book, not James’. Don’t touch what isn’t yours.` has no
     stray quote phoneme or pause in `James’` or `Don’t`.
4. Check sentence ends.
   - `The parcel went to Main St.` and `I asked Dr.` still end cleanly.
5. Check the straight-apostrophe controls.
   - `Dr. Smith's` matches `Dr. Smith’s`; `Smee's` matches `Smee’s`.

## Pass criteria

- Abbreviations do not split TTS blocks or introduce block-gap pauses.
- Curly and straight apostrophe forms produce identical speech.
- Possessives stay one timed/highlighted word.

## Result

- 2026-12-28: User reported all manual checks passed on release build.
