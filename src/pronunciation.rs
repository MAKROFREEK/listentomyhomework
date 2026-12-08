//! Friendly respellings for names the English lexicon does not know.
//!
//! A reader writes `nastenka = Nah-STEN-kuh`; this module converts the
//! respelling to Kokoro phonemes and hands the map to the G2P lexicon.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use sha2::{Digest, Sha256};

/// Vowels, longest first so a two- or three-letter spelling wins.
const VOWELS: &[(&str, &str)] = &[
    ("air", "ɛɹ"),
    ("eer", "ɪɹ"),
    ("eye", "I"),
    ("oor", "ʊɹ"),
    ("ah", "ɑ"),
    ("ar", "ɑɹ"),
    ("aw", "ɔ"),
    ("ay", "A"),
    ("ee", "i"),
    ("er", "ɚ"),
    ("oh", "O"),
    ("oo", "u"),
    ("or", "ɔɹ"),
    ("ow", "W"),
    ("oy", "Y"),
    ("uh", "ə"),
    ("ur", "ɜɹ"),
    ("a", "æ"),
    ("e", "ɛ"),
    ("i", "ɪ"),
    ("o", "ɑ"),
    ("u", "ʌ"),
];

/// Consonants, longest first so `sh` wins over `s`.
const CONSONANTS: &[(&str, &str)] = &[
    ("ch", "ʧ"),
    ("dh", "ð"),
    ("ng", "ŋ"),
    ("sh", "ʃ"),
    ("th", "θ"),
    ("zh", "ʒ"),
    ("b", "b"),
    ("d", "d"),
    ("f", "f"),
    ("g", "ɡ"),
    ("h", "h"),
    ("j", "ʤ"),
    ("k", "k"),
    ("l", "l"),
    ("m", "m"),
    ("n", "n"),
    ("p", "p"),
    ("r", "ɹ"),
    ("s", "s"),
    ("t", "t"),
    ("v", "v"),
    ("w", "w"),
    ("y", "j"),
    ("z", "z"),
];

const STRESS: char = 'ˈ';

/// One respelling problem, tied to the editor line it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Line {}: {}", self.line, self.message)
    }
}

/// Converts one friendly respelling to Kokoro phonemes.
///
/// Syllables split on `-`. An uppercase letter marks its syllable as carrying
/// primary stress, except a name's leading capital, which is ignored; otherwise
/// the first syllable is stressed. Stress lands before the syllable's onset,
/// e.g. `Nah-STEN-kuh` -> `nɑˈstɛnkə`.
pub fn respelling_to_phonemes(respelling: &str) -> Result<String, String> {
    if respelling.is_empty() {
        return Err("respelling is empty".to_owned());
    }
    if respelling.chars().any(char::is_whitespace) {
        return Err("respelling contains whitespace".to_owned());
    }

    let syllables: Vec<&str> = respelling.split('-').collect();
    if syllables.iter().any(|syllable| syllable.is_empty()) {
        return Err("respelling has an empty syllable".to_owned());
    }

    let mut converted = Vec::with_capacity(syllables.len());
    let mut any_stressed = false;
    let mut skipped_initial_capital = false;
    for syllable in syllables {
        // A name's leading capital is not a stress mark: `Nah-STEN-kuh` and
        // `Nah-sten-kuh` both behave as if `Nah` were lowercase.
        let stressed = syllable.chars().any(|character| {
            if skipped_initial_capital {
                character.is_uppercase()
            } else {
                skipped_initial_capital = true;
                false
            }
        });
        any_stressed |= stressed;
        let (phonemes, has_vowel) = convert_syllable(syllable)?;
        if !has_vowel {
            return Err(format!("syllable `{syllable}` has no vowel"));
        }
        converted.push((stress_mark(stressed), phonemes));
    }
    if !any_stressed && let Some(first) = converted.first_mut() {
        first.0 = Some(STRESS);
    }

    let mut out = String::new();
    for (stress, phonemes) in converted {
        if let Some(mark) = stress {
            out.push(mark);
        }
        out.push_str(&phonemes);
    }
    Ok(out)
}

fn stress_mark(stressed: bool) -> Option<char> {
    stressed.then_some(STRESS)
}

/// Returns the syllable's phonemes and whether it contained a vowel.
fn convert_syllable(syllable: &str) -> Result<(String, bool), String> {
    let chars: Vec<char> = syllable.chars().collect();
    let mut out = String::new();
    let mut has_vowel = false;
    let mut index = 0;
    while index < chars.len() {
        let mut matched = false;
        for len in (1..=3).rev() {
            if index + len > chars.len() {
                continue;
            }
            let candidate: String = chars[index..index + len].iter().collect();
            let lower = candidate.to_lowercase();
            if let Some((_, phonemes)) = VOWELS.iter().find(|(key, _)| *key == lower) {
                out.push_str(phonemes);
                has_vowel = true;
                index += len;
                matched = true;
                break;
            }
            if let Some((_, phonemes)) = CONSONANTS.iter().find(|(key, _)| *key == lower) {
                out.push_str(phonemes);
                index += len;
                matched = true;
                break;
            }
        }
        if !matched {
            let character = chars[index];
            return Err(format!(
                "unknown character `{character}` at position {}",
                index + 1
            ));
        }
    }
    Ok((out, has_vowel))
}

/// Parsed pronunciation overrides, one entry per lowercased name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PronunciationMap {
    entries: BTreeMap<String, String>,
}

impl PronunciationMap {
    /// Parses the editor text. Returns the map and the normalized text that
    /// should be stored, or every failing line.
    pub fn parse(text: &str) -> Result<(Self, String), Vec<ParseError>> {
        let mut entries = BTreeMap::new();
        let mut first_line: HashMap<String, usize> = HashMap::new();
        let mut normalized = Vec::new();
        let mut errors = Vec::new();

        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            let raw = raw.trim();
            if raw.is_empty() {
                continue;
            }
            let Some((name, value)) = raw.split_once('=') else {
                errors.push(ParseError {
                    line,
                    message: "expected `name = respelling`".to_owned(),
                });
                continue;
            };
            let name = name.trim();
            let value = value.trim();
            if name.is_empty() {
                errors.push(ParseError {
                    line,
                    message: "the name before `=` is empty".to_owned(),
                });
                continue;
            }
            if !name
                .chars()
                .all(|character| character.is_alphabetic() || is_apostrophe(character))
            {
                errors.push(ParseError {
                    line,
                    message: format!("name `{name}` must contain only letters and apostrophes"),
                });
                continue;
            }
            let key = name.to_lowercase();
            if let Some(first) = first_line.get(&key) {
                errors.push(ParseError {
                    line,
                    message: format!("duplicate name `{key}` (first defined on line {first})"),
                });
                continue;
            }
            if value.is_empty() {
                errors.push(ParseError {
                    line,
                    message: "the respelling after `=` is empty".to_owned(),
                });
                continue;
            }
            let phonemes = match respelling_to_phonemes(value) {
                Ok(phonemes) => phonemes,
                Err(message) => {
                    errors.push(ParseError { line, message });
                    continue;
                }
            };
            first_line.insert(key.clone(), line);
            normalized.push(format!("{key} = {value}"));
            entries.insert(key, phonemes);
        }

        if !errors.is_empty() {
            return Err(errors);
        }
        Ok((Self { entries }, normalized.join("\n")))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|(name, phonemes)| (name.as_str(), phonemes.as_str()))
    }

    /// Canonical digest over the sorted `name=phonemes` pairs, so whitespace
    /// and line order do not change the cache key.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        for (name, phonemes) in &self.entries {
            for part in [name.as_str(), phonemes.as_str()] {
                hasher.update((part.len() as u64).to_le_bytes());
                hasher.update(part.as_bytes());
            }
        }
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

fn is_apostrophe(character: char) -> bool {
    matches!(character, '\'' | '‘' | '’')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vowel_table_covers_every_listed_spelling() {
        for (spelling, phonemes) in VOWELS {
            let respelling = format!("b{spelling}");
            assert_eq!(
                respelling_to_phonemes(&respelling).unwrap(),
                format!("ˈb{phonemes}"),
                "{spelling}"
            );
        }
    }

    #[test]
    fn consonant_table_covers_every_listed_spelling() {
        for (spelling, phonemes) in CONSONANTS {
            let respelling = format!("{spelling}a");
            assert_eq!(
                respelling_to_phonemes(&respelling).unwrap(),
                format!("ˈ{phonemes}æ"),
                "{spelling}"
            );
        }
    }

    #[test]
    fn longest_match_wins_for_every_overlap() {
        assert_eq!(respelling_to_phonemes("sha").unwrap(), "ˈʃæ");
        assert_eq!(respelling_to_phonemes("cha").unwrap(), "ˈʧæ");
        assert_eq!(respelling_to_phonemes("thah").unwrap(), "ˈθɑ");
        assert_eq!(respelling_to_phonemes("dha").unwrap(), "ˈðæ");
        assert_eq!(respelling_to_phonemes("nga").unwrap(), "ˈŋæ");
        assert_eq!(respelling_to_phonemes("zha").unwrap(), "ˈʒæ");
        assert_eq!(respelling_to_phonemes("see").unwrap(), "ˈsi");
        assert_eq!(respelling_to_phonemes("boo").unwrap(), "ˈbu");
        assert_eq!(respelling_to_phonemes("bay").unwrap(), "ˈbA");
        assert_eq!(respelling_to_phonemes("beye").unwrap(), "ˈbI");
        assert_eq!(respelling_to_phonemes("boh").unwrap(), "ˈbO");
        assert_eq!(respelling_to_phonemes("bow").unwrap(), "ˈbW");
        assert_eq!(respelling_to_phonemes("boy").unwrap(), "ˈbY");
        assert_eq!(respelling_to_phonemes("bar").unwrap(), "ˈbɑɹ");
        assert_eq!(respelling_to_phonemes("ber").unwrap(), "ˈbɚ");
        assert_eq!(respelling_to_phonemes("bur").unwrap(), "ˈbɜɹ");
    }

    #[test]
    fn stress_is_written_before_the_stressed_onset() {
        assert_eq!(respelling_to_phonemes("Nah-STEN-kuh").unwrap(), "nɑˈstɛnkə");
        assert_eq!(respelling_to_phonemes("nah-sten-kuh").unwrap(), "ˈnɑstɛnkə");
        assert_eq!(respelling_to_phonemes("nAh-sten-kuh").unwrap(), "ˈnɑstɛnkə");
        assert_eq!(respelling_to_phonemes("na-AH-sten").unwrap(), "næˈɑstɛn");
        assert_eq!(respelling_to_phonemes("NAH-STEN").unwrap(), "ˈnɑˈstɛn");
    }

    #[test]
    fn malformed_respellings_are_errors() {
        assert_eq!(
            respelling_to_phonemes("nastenka?"),
            Err("unknown character `?` at position 9".to_owned())
        );
        assert_eq!(
            respelling_to_phonemes("nah--sten"),
            Err("respelling has an empty syllable".to_owned())
        );
        assert_eq!(
            respelling_to_phonemes("-nah"),
            Err("respelling has an empty syllable".to_owned())
        );
        assert_eq!(
            respelling_to_phonemes("ng"),
            Err("syllable `ng` has no vowel".to_owned())
        );
        assert_eq!(
            respelling_to_phonemes("nah sten"),
            Err("respelling contains whitespace".to_owned())
        );
        assert_eq!(
            respelling_to_phonemes(""),
            Err("respelling is empty".to_owned())
        );
    }

    #[test]
    fn map_parses_normalizes_and_lowercases_keys() {
        let (map, text) =
            PronunciationMap::parse("  Nastenka = Nah-STEN-kuh  \n\nnastenka's = NAH-sten-kuhz\n")
                .unwrap();

        assert_eq!(text, "nastenka = Nah-STEN-kuh\nnastenka's = NAH-sten-kuhz");
        assert_eq!(
            map.entries().collect::<Vec<_>>(),
            vec![("nastenka", "nɑˈstɛnkə"), ("nastenka's", "ˈnɑstɛnkəz")]
        );
    }

    #[test]
    fn empty_text_clears_the_map() {
        let (map, text) = PronunciationMap::parse(" \n\t\n").unwrap();

        assert!(map.is_empty());
        assert_eq!(text, "");
    }

    #[test]
    fn every_bad_line_is_reported() {
        let errors = PronunciationMap::parse(
            "missing equals\n= no name\nbad name! = nah\nNastenka = Nah-STEN-kuh\nNASTENKA = other\nblank = a b\n",
        )
        .unwrap_err();

        let lines: Vec<usize> = errors.iter().map(|error| error.line).collect();
        assert_eq!(lines, vec![1, 2, 3, 5, 6]);
        assert!(errors[3].message.contains("duplicate name `nastenka`"));
        assert!(errors[3].message.contains("line 4"));
        assert_eq!(
            errors[4].message,
            "respelling contains whitespace".to_owned()
        );
    }

    #[test]
    fn digest_ignores_layout_and_changes_with_content() {
        let (first, _) = PronunciationMap::parse("nastenka = Nah-STEN-kuh").unwrap();
        let (second, _) = PronunciationMap::parse("\n  NASTENKA = Nah-STEN-kuh  \n").unwrap();
        let (third, _) = PronunciationMap::parse("nastenka = Nah-sten-kuh").unwrap();

        assert_eq!(first.digest(), second.digest());
        assert_ne!(first.digest(), third.digest());
        assert_eq!(first.digest().len(), 64);
        assert_eq!(PronunciationMap::default().digest().len(), 64);
    }
}
