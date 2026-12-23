# Manual: pronunciation overrides and fallback

Ticket 15 lets the reader map a name to a friendly respelling so Kokoro speaks
it instead of spelling the letters. Ticket 31 adds a best-effort fallback for
unmapped out-of-vocabulary names and words: ordinary alphabetic tokens of 3+
characters use bundled pure-Rust espeak-ng rules; acronyms, 1–2 letter tokens,
and symbols keep the letter-spelling fallback. This check needs the Kokoro
assets and an audio device, so it is not part of `cargo test`.

Fixtures:

- `tests/fixtures/manual-pronunciation.txt` contains `Nastenka`, `Nastenka's`,
  and `NASTENKA`.
- `tests/fixtures/manual-pronunciation-fallback.txt` contains the fallback
  names and acronyms.

The English espeak-ng data is embedded in the binary and extracted lazily to
`<app-data>/espeak-ng-data` on the first out-of-vocabulary word. Saving or
reloading a pronunciation map reuses that directory.

## Setup

```sh
cargo run --release
```

Use `--release` for listening checks; debug builds make model load and
synthesis much slower.

## Fallback listening check

1. Open `tests/fixtures/manual-pronunciation-fallback.txt` with an empty
   Pronunciation map. Play each paragraph from the start.
   - `Knecht`, `Castalia`, `Zaberwald`, `Feuilleton`, `Bach`, `Mozart`, and
     `Amadeus` speak as name-like words, not letter strings.
   - Possessives and plurals (`Knecht's`, `Knechts`, `Castalia's`,
     `Zaberwald's`, `Feuilletons`) sound like the base name plus the ending.
   - `NASTENKA`, `NASA`, `PDFs`, `AI`, and `qx` stay letter-spelled or
     dictionary-resolved; they do not turn into guessed words.
2. Confirm the first out-of-vocabulary paragraph does not show a model-load
   spinner and playback still starts normally. The data directory should exist
   only after that first fallback word.
3. Stop playback. Enter `knecht = Nekt` in **Pronunciation** and click **Save**.
   Play paragraph 1 again.
   - `Knecht` now uses the mapped `nɛkt` sound; the fallback never overrides a
     saved map.

## PDF word-splitting check

1. Open `tests/fixtures/pdf/pronunciation.pdf` and play it from the start.
   - `was` sounds like the whole word `wʌz`, not `w` + `as` and not a cut-off
     `wuh?` followed by the rest of the sentence.
   - `janitor`, `justice`, `juice`, `jump`, `judge`, and `magic` speak with a
     normal /dʒ/ sound, not a "jay" prefix followed by the rest of the word.
   - The word highlight covers each whole word, never a lone `j` or `w`.
2. If available, open the PDF that showed the issue and play the paragraph
   containing `janitor` and `was`.
   - The same words are spoken whole and the highlight spans match the source
     words.

## Settings round trip

1. Open `tests/fixtures/manual-pronunciation.txt`. Play the first paragraph
   before mapping anything.
   - `Nastenka` is spoken with the best-effort fallback, not as a string of
     letter names. The third paragraph's `NASTENKA` still uses letter names
     until it is mapped.
2. Stop playback. Open **Menu > Settings** and choose **Pronunciation**.
3. Enter `nastenka = Nah-STEN-kuh` and click **Save**.
   - The editor keeps the normalized line, the Save button disables, and a
     notice says `Pronunciation reloaded.` Reload voice is also disabled. No
     model-load spinner appears.
4. Play the first paragraph from the start.
   - The name is spoken as `nɑˈstɛnkə`, not as the fallback pronunciation.
   - The word highlight still tracks the source word.
5. Play the second paragraph.
   - The possessive is spoken as the mapped name plus a `z` sound.
6. Play the third paragraph.
   - The all-caps spelling uses the same mapped phonemes.
7. Stop playback. Reopen **Pronunciation** and add a blank line and different
   spacing around the same entry. Save.
   - The editor reopens in normalized form and playback does not need to
     restart: the canonical map did not change.
8. Change the entry to `nastenka = Nah-sten-kuh` and Save.
   - The stress moves to the first syllable.
9. Enter each of these and click **Save**:
   - `nastenka = nah?`
   - `nastenka = nah--sten`
   - `= Nah-STEN-kuh`
   - `nastenka`
   - `nastenka = nah sten`
   - `missing =` then re-add `nastenka = Nah-STEN-kuh` below it, then a
     duplicate `NASTENKA = Nah-sten-kuh`.
   - Every failing line is named. The editor keeps the text and the previously
     saved map still speaks on the next playback.
10. Quit and relaunch. Open the fixture and play again.
    - The saved mapping is still active.
11. Clear the editor and click **Save**. Play again.
    - `Nastenka` and `Nastenka's` return to the best-effort fallback;
      unmapped `NASTENKA` returns to letter spelling.

## Reload while playing

1. Play the first paragraph. While it is playing, change the map to a clearly
   different stress and click **Reload voice**.
   - Playback restarts at the current spoken word with the changed stress.
   - No model-load spinner appears, and the existing word highlight still
     tracks the source word.
2. Pause playback, change the map, and click **Reload voice**.
   - The notice appears, but audio does not start. The next Play uses the new
     map.

## Listener records

- Fallback names sound like words, not letters: yes / no
- Possessive/plural fallback keeps the base name: yes / no
- Acronyms and short tokens keep letter/dictionary spelling: yes / no
- Manual map wins over fallback: yes / no
- Fallback data prepared lazily without model-load spinner: yes / no
- PDF `was` sounds like one word: yes
- PDF j-words use /dʒ/, not a "jay" prefix: yes
- Word highlight covers whole PDF words: yes
- Map applied at first playback after Save: yes / no
- Reload voice applied without model reload: yes / no
- Reload voice while playing restarted at the spoken word: yes / no
- Reload voice while paused did not start audio: yes / no
- First paragraph sounds like `nɑˈstɛnkə`: yes / no
- Possessive sounds like the name plus `z`: yes / no
- All-caps spelling sounds the same: yes / no
- Stress moved after the respelling changed: yes / no
- Invalid maps rejected with the failing line named: yes / no
- Mapping survived restart: yes / no
- Clearing restored best-effort fallback and letter-spelled acronyms: yes / no
- Notes: 2026-12-22 PDF word-splitting check passed on `4d4b0bb`.

## Pass criteria

- Fallback OOV names produce plausible name-like phonemes without manual
  mappings; acronyms and short tokens remain letter-spelled or
  dictionary-resolved.
- Mapping a name still overrides the fallback for every casing, and invalid
  maps never replace the stored map.
- A saved mapping changes the spoken name without changing source text or word
  timing.
- `Nastenka`, `NASTENKA`, and `Nastenka's` resolve to the same map entry.
- An empty editor clears the map and returns title-case names to the fallback.
- A restart keeps the saved map.
