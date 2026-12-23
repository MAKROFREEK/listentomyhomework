# Manual: pronunciation overrides

Ticket 15 lets the reader map a name to a friendly respelling so Kokoro speaks
it instead of spelling the letters. This check needs the Kokoro assets and an
audio device, so it is not part of `cargo test`.

Fixture: `tests/fixtures/manual-pronunciation.txt`, which contains `Nastenka`,
`Nastenka's`, and `NASTENKA`.

## Setup

```sh
cargo run
```

## Settings round trip

1. Open the fixture. Play the first paragraph before mapping anything.
   - The name is spoken as a string of letter names.
2. Stop playback. Open **Menu > Settings** and choose **Pronunciation**.
3. Enter `nastenka = Nah-STEN-kuh` and click **Save**.
   - The editor keeps the normalized line, the Save button disables, and a
     notice says `Pronunciation reloaded.` Reload voice is also disabled. No
     model-load spinner appears.
4. Play the first paragraph from the start.
   - The name is spoken as `nɑˈstɛnkə`, not as letters.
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
    - The name returns to the letter-spelling fallback.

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
- Clearing restored letter spelling: yes / no
- Notes:

## Pass criteria

- A saved mapping changes the spoken name without changing source text or word
  timing.
- `Nastenka`, `NASTENKA`, and `Nastenka's` resolve to the same map entry.
- Invalid maps never replace the stored map and name the failing line.
- An empty editor clears the map.
- A restart keeps the saved map; clearing it restores the letter spelling.
