use std::borrow::Cow;
use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use espeak_ng::Translator;
use misaki_rs::fallback::FallbackError;
use misaki_rs::lexicon::PhonemeEntry;
use misaki_rs::{Fallback, G2P, Language};

use crate::pronunciation::PronunciationMap;

const ESPEAK_DATA_MARKER: &str = ".ltmh-espeak-0.2.0";
const ESPEAK_LANGUAGE_US: &str = "en-us";
const ESPEAK_LANGUAGE_GB: &str = "en";

/// The Kokoro-82M phoneme vocabulary, copied from the upstream `config.json`
/// pinned by `richardr1126/Kokoro-82M-OpenReader`. `tests/fixtures/kokoro_vocab.json`
/// keeps the source copy checked in; a test verifies every id here against it.
const KOKORO_VOCAB: &[(char, i64)] = &[
    (';', 1),
    (':', 2),
    (',', 3),
    ('.', 4),
    ('!', 5),
    ('?', 6),
    ('—', 9),
    ('…', 10),
    ('"', 11),
    ('(', 12),
    (')', 13),
    ('“', 14),
    ('”', 15),
    (' ', 16),
    ('̃', 17),
    ('ʣ', 18),
    ('ʥ', 19),
    ('ʦ', 20),
    ('ʨ', 21),
    ('ᵝ', 22),
    ('ꭧ', 23),
    ('A', 24),
    ('I', 25),
    ('O', 31),
    ('Q', 33),
    ('S', 35),
    ('T', 36),
    ('W', 39),
    ('Y', 41),
    ('ᵊ', 42),
    ('a', 43),
    ('b', 44),
    ('c', 45),
    ('d', 46),
    ('e', 47),
    ('f', 48),
    ('h', 50),
    ('i', 51),
    ('j', 52),
    ('k', 53),
    ('l', 54),
    ('m', 55),
    ('n', 56),
    ('o', 57),
    ('p', 58),
    ('q', 59),
    ('r', 60),
    ('s', 61),
    ('t', 62),
    ('u', 63),
    ('v', 64),
    ('w', 65),
    ('x', 66),
    ('y', 67),
    ('z', 68),
    ('ɑ', 69),
    ('ɐ', 70),
    ('ɒ', 71),
    ('æ', 72),
    ('β', 75),
    ('ɔ', 76),
    ('ɕ', 77),
    ('ç', 78),
    ('ɖ', 80),
    ('ð', 81),
    ('ʤ', 82),
    ('ə', 83),
    ('ɚ', 85),
    ('ɛ', 86),
    ('ɜ', 87),
    ('ɟ', 90),
    ('ɡ', 92),
    ('ɥ', 99),
    ('ɨ', 101),
    ('ɪ', 102),
    ('ʝ', 103),
    ('ɯ', 110),
    ('ɰ', 111),
    ('ŋ', 112),
    ('ɳ', 113),
    ('ɲ', 114),
    ('ɴ', 115),
    ('ø', 116),
    ('ɸ', 118),
    ('θ', 119),
    ('œ', 120),
    ('ɹ', 123),
    ('ɾ', 125),
    ('ɻ', 126),
    ('ʁ', 128),
    ('ɽ', 129),
    ('ʂ', 130),
    ('ʃ', 131),
    ('ʈ', 132),
    ('ʧ', 133),
    ('ʊ', 135),
    ('ʋ', 136),
    ('ʌ', 138),
    ('ɣ', 139),
    ('ɤ', 140),
    ('χ', 142),
    ('ʎ', 143),
    ('ʒ', 147),
    ('ʔ', 148),
    ('ˈ', 156),
    ('ˌ', 157),
    ('ː', 158),
    ('ʰ', 162),
    ('ʲ', 164),
    ('↓', 169),
    ('→', 171),
    ('↗', 172),
    ('↘', 173),
    ('ᵻ', 177),
];

/// One source token and the phonemes it speaks. The text is kept because word
/// timing maps the spoken word back to the source offsets it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechToken {
    pub text: String,
    pub whitespace: bool,
    pub phonemes: String,
}

/// The phoneme string and the source tokens that produced it. `tokens` may
/// contain tokens with no phonemes; they still belong to the source word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tokenized {
    pub phonemes: String,
    pub tokens: Vec<SpeechToken>,
}

/// Grapheme-to-phoneme conversion for one language. Implementations stay
/// independent from ONNX so tokenization tests need no model or runtime device.
pub trait G2p: Send + Sync {
    /// The phoneme string and source token stream for `text`.
    fn tokenize(&self, text: &str) -> Result<Tokenized, G2pError>;

    /// The Kokoro phoneme string for `text`.
    fn phonemes(&self, text: &str) -> Result<String, G2pError> {
        Ok(self.tokenize(text)?.phonemes)
    }

    /// The Kokoro input ids for `text`.
    fn tokens(&self, text: &str) -> Result<Vec<i64>, G2pError> {
        Ok(phoneme_tokens(&self.phonemes(text)?))
    }
}

/// English G2P with the Kokoro vocabulary. American English is the v1 voice set.
pub struct EnglishG2p {
    inner: G2P,
}

impl EnglishG2p {
    pub fn new() -> Self {
        Self::with_language_in(Language::EnglishUS, scratch_espeak_root())
    }

    pub fn with_language(language: Language) -> Self {
        Self::with_language_in(language, scratch_espeak_root())
    }

    fn with_language_in(language: Language, espeak_root: PathBuf) -> Self {
        let british = matches!(language, Language::EnglishGB);
        let fallback = BestEffortFallback::new(espeak_root, british);
        let mut inner = G2P::with_fallback(language, Some(Box::new(fallback)));
        // The fallback always returns phonemes or falls back to SpellOut.
        inner.unk = String::new();
        Self { inner }
    }

    /// Builds the G2P with reader-supplied names overriding the dictionary.
    /// Both the lowercased key and its capitalized form are inserted, because
    /// misaki checks an exact key before it checks the case variant: a real
    /// key such as `March` would otherwise shadow the reader's mapping.
    pub fn with_pronunciations(pronunciations: &PronunciationMap) -> Self {
        Self::with_pronunciations_in(pronunciations, &scratch_espeak_root())
    }

    /// Builds the G2P and stores the bundled fallback data under `data_root`.
    pub fn with_pronunciations_in(pronunciations: &PronunciationMap, data_root: &Path) -> Self {
        let mut g2p = Self::with_language_in(Language::EnglishUS, data_root.to_path_buf());
        for (name, phonemes) in pronunciations.entries() {
            let entry = PhonemeEntry::Simple(phonemes.to_owned());
            g2p.inner
                .lexicon
                .golds
                .insert(name.to_owned(), entry.clone());
            if let Some(capitalized) = capitalized(name)
                && capitalized != name
            {
                g2p.inner.lexicon.golds.insert(capitalized, entry);
            }
        }
        g2p
    }
}

impl Default for EnglishG2p {
    fn default() -> Self {
        Self::new()
    }
}

fn capitalized(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let first = chars.next()?;
    let mut capitalized = String::new();
    for upper in first.to_uppercase() {
        capitalized.push(upper);
    }
    capitalized.push_str(chars.as_str());
    Some(capitalized)
}

impl G2p for EnglishG2p {
    fn tokenize(&self, text: &str) -> Result<Tokenized, G2pError> {
        let text = strip_bracketed_citations(text);
        let text = normalize_apostrophes(&text);
        if text.trim().is_empty() {
            return Err(G2pError::EmptyText);
        }

        let (phonemes, tokens) = self.inner.g2p(&text)?;
        let phonemes = phonemes.trim();
        if phonemes.is_empty() {
            return Err(G2pError::EmptyText);
        }

        Ok(Tokenized {
            phonemes: phonemes.to_owned(),
            tokens: tokens
                .into_iter()
                .map(|token| SpeechToken {
                    text: token.text,
                    whitespace: !token.whitespace.is_empty(),
                    phonemes: token.phonemes.unwrap_or_default(),
                })
                .collect(),
        })
    }
}

/// Maps a Kokoro phoneme character to its input id.
pub fn token_id(symbol: char) -> Option<i64> {
    KOKORO_VOCAB
        .iter()
        .find_map(|&(known, id)| (known == symbol).then_some(id))
}

/// Maps a phoneme string to Kokoro input ids. Characters outside the vocabulary
/// are dropped; the model only receives ids it knows.
pub fn phoneme_tokens(phonemes: &str) -> Vec<i64> {
    phonemes.chars().filter_map(token_id).collect()
}

/// Normalizes curly single quotes to ASCII apostrophes so misaki and the
/// fallback treat curly possessives and contractions like their straight forms.
/// Drops a trailing plural-possessive apostrophe (`James'`, `dogs'`) so it is
/// not spoken as a stray quote phoneme.
fn normalize_apostrophes(text: &str) -> Cow<'_, str> {
    let mut characters: Vec<char> = text
        .chars()
        .map(|character| match character {
            '’' | '‘' => '\'',
            other => other,
        })
        .collect();
    let had_curly = text.contains(['’', '‘']);

    let mut normalized = Vec::with_capacity(characters.len());
    let mut removed_apostrophe = false;
    for index in 0..characters.len() {
        let character = characters[index];
        if character == '\''
            && matches!(normalized.last(), Some('s' | 'S'))
            && characters
                .get(index + 1)
                .is_none_or(|next| !next.is_alphabetic())
        {
            removed_apostrophe = true;
            continue;
        }
        normalized.push(character);
    }
    characters = normalized;

    if !had_curly && !removed_apostrophe {
        return Cow::Borrowed(text);
    }
    Cow::Owned(characters.into_iter().collect())
}

/// Drops square-bracketed citations such as `[1]` and `[citation needed]`.
/// An unclosed bracket is kept as written.
fn strip_bracketed_citations(text: &str) -> Cow<'_, str> {
    if !text.contains('[') {
        return Cow::Borrowed(text);
    }

    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        let Some(end) = rest[start + 1..].find(']') else {
            break;
        };
        out.push_str(&rest[..start]);
        while out.ends_with(' ') {
            out.pop();
        }
        rest = rest[start + end + 2..].trim_start_matches(' ');
        if !out.is_empty() && !rest.is_empty() && !rest.starts_with(['.', ',', ';', ':', '!', '?'])
        {
            out.push(' ');
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

static PREPARE_ESPEAK_DATA: Mutex<()> = Mutex::new(());

fn scratch_espeak_root() -> PathBuf {
    std::env::temp_dir().join(format!("listentomyhomework-espeak-{}", std::process::id()))
}

fn espeak_data_ready(data_dir: &Path) -> bool {
    data_dir.join(ESPEAK_DATA_MARKER).is_file()
}

/// Extracts the bundled English espeak-ng data on first use. The app keeps it
/// beside the library database under `<app-data>/espeak-ng-data`.
fn prepare_espeak_data(root: &Path) -> Result<PathBuf, String> {
    let data_dir = root.join("espeak-ng-data");
    if espeak_data_ready(&data_dir) {
        return Ok(data_dir);
    }
    let _guard = PREPARE_ESPEAK_DATA
        .lock()
        .map_err(|error| format!("espeak data lock poisoned: {error}"))?;
    if espeak_data_ready(&data_dir) {
        return Ok(data_dir);
    }
    espeak_ng::install_bundled_language(&data_dir, "en")
        .map_err(|error| format!("cannot install espeak-ng data: {error}"))?;
    fs::write(data_dir.join(ESPEAK_DATA_MARKER), "0.2.0")
        .map_err(|error| format!("cannot mark espeak-ng data: {error}"))?;
    Ok(data_dir)
}

/// Out-of-vocabulary fallback: espeak-ng for ordinary words and names, letter
/// spelling for acronyms, short tokens, and symbols.
struct BestEffortFallback {
    root: PathBuf,
    british: bool,
    data_dir: OnceLock<Result<PathBuf, String>>,
    cache: Mutex<HashMap<String, String>>,
}

impl BestEffortFallback {
    fn new(root: PathBuf, british: bool) -> Self {
        Self {
            root,
            british,
            data_dir: OnceLock::new(),
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn espeak_phonemes(&self, word: &str) -> Result<String, String> {
        if let Ok(cache) = self.cache.lock()
            && let Some(phonemes) = cache.get(word)
        {
            return Ok(phonemes.clone());
        }

        let data_dir = self
            .data_dir
            .get_or_init(|| prepare_espeak_data(&self.root))
            .clone()?;
        let language = if self.british {
            ESPEAK_LANGUAGE_GB
        } else {
            ESPEAK_LANGUAGE_US
        };
        let translator = Translator::new(language, Some(&data_dir))
            .map_err(|error| format!("espeak-ng translator failed: {error}"))?;
        let ipa = translator
            .text_to_ipa(word)
            .map_err(|error| format!("espeak-ng failed for `{word}`: {error}"))?;
        let phonemes = convert_espeak_phonemes(&ipa);
        if phonemes.is_empty() {
            return Err(format!("espeak-ng produced no phonemes for `{word}`"));
        }
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(word.to_owned(), phonemes.clone());
        }
        Ok(phonemes)
    }
}

impl Fallback for BestEffortFallback {
    fn phonemize(&self, word: &str) -> Result<String, FallbackError> {
        if should_spell_out(word) {
            return SpellOut.phonemize(word);
        }
        match self.espeak_phonemes(word) {
            Ok(phonemes) => Ok(phonemes),
            Err(_) => SpellOut.phonemize(word),
        }
    }
}

/// Acronyms, 1–2 letter tokens, and symbols keep the deterministic letter
/// spelling; ordinary alphabetic OOV words use the rule-based fallback.
fn should_spell_out(word: &str) -> bool {
    let letters: Vec<char> = word.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    if letters.len() < 3 {
        return true;
    }
    let stem = word
        .strip_suffix("'s")
        .or_else(|| word.strip_suffix("’s"))
        .unwrap_or(word);
    let stem_letters: Vec<char> = stem.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    stem_letters.len() >= 2 && stem_letters.iter().all(|c| c.is_ascii_uppercase())
}

/// Converts the pure-Rust espeak-ng en-us IPA to the Kokoro/misaki phoneme
/// alphabet. Follows the misaki-rs espeak cleanup mapping (MIT).
fn convert_espeak_phonemes(ipa: &str) -> String {
    let mut phonemes = ipa.trim().to_owned();
    const E2M: &[(&str, &str)] = &[
        ("ʔˌn\u{0329}", "ʔn"),
        ("ʔn\u{0329}", "ʔn"),
        ("a^ɪ", "I"),
        ("aɪ", "I"),
        ("a^ʊ", "W"),
        ("aʊ", "W"),
        ("d^ʒ", "ʤ"),
        ("dʒ", "ʤ"),
        ("e^ɪ", "A"),
        ("eɪ", "A"),
        ("t^ʃ", "ʧ"),
        ("tʃ", "ʧ"),
        ("ɔ^ɪ", "Y"),
        ("ɔɪ", "Y"),
        ("ə^l", "ᵊl"),
        ("ʲo", "jo"),
        ("ʲə", "jə"),
        ("ʲ", ""),
        ("ɚ", "əɹ"),
        ("r", "ɹ"),
        ("x", "k"),
        ("ç", "k"),
        ("ɐ", "ə"),
        ("ɬ", "l"),
        ("\u{0303}", ""),
    ];
    for (old, new) in E2M {
        phonemes = phonemes.replace(old, new);
    }

    let chars: Vec<char> = phonemes.chars().collect();
    let mut normalized = String::with_capacity(phonemes.len());
    let mut index = 0;
    while index < chars.len() {
        if index + 1 < chars.len()
            && chars[index + 1] == '\u{0329}'
            && !chars[index].is_whitespace()
        {
            normalized.push('ᵊ');
            normalized.push(chars[index]);
            index += 2;
        } else if chars[index] == '\u{0329}' {
            index += 1;
        } else {
            normalized.push(chars[index]);
            index += 1;
        }
    }

    normalized = normalized
        .replace("o^ʊ", "O")
        .replace("oʊ", "O")
        .replace("ɜːɹ", "ɜɹ")
        .replace("ɜː", "ɜɹ")
        .replace("ɪə", "iə")
        .replace('ː', "");
    normalized
        .replace('o', "ɔ")
        .replace('ɾ', "T")
        .replace('ʔ', "t")
        .replace('^', "")
}

/// Deterministic fallback for words no dictionary or rule covers: speak the
/// letter names, e.g. `qzxwv` becomes "kju zi ɛks dʌbəlju vi".
struct SpellOut;

impl Fallback for SpellOut {
    fn phonemize(&self, word: &str) -> Result<String, FallbackError> {
        let mut parts = Vec::new();
        for letter in word.chars() {
            let letter = letter.to_ascii_lowercase();
            if letter.is_ascii_lowercase() {
                parts.push(LETTER_NAMES[(letter as u8 - b'a') as usize]);
            }
        }

        if parts.is_empty() {
            return Err(FallbackError::NoPhonemes {
                word: word.to_owned(),
            });
        }
        Ok(parts.join(" "))
    }
}

const LETTER_NAMES: [&str; 26] = [
    "A",
    "bi",
    "si",
    "di",
    "i",
    "ɛf",
    "ʤi",
    "Aʧ",
    "I",
    "ʤA",
    "kA",
    "ɛl",
    "ɛm",
    "ɛn",
    "O",
    "pi",
    "kju",
    "ɑɹ",
    "ɛs",
    "ti",
    "ju",
    "vi",
    "dʌbəlju",
    "ɛks",
    "wI",
    "zi",
];

#[derive(Debug)]
pub enum G2pError {
    EmptyText,
    Backend(misaki_rs::g2p::G2PError),
}

impl fmt::Display for G2pError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyText => formatter.write_str("text has no pronounceable content"),
            Self::Backend(error) => write!(formatter, "g2p backend failed: {error}"),
        }
    }
}

impl Error for G2pError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::EmptyText => None,
            Self::Backend(error) => Some(error),
        }
    }
}

impl From<misaki_rs::g2p::G2PError> for G2pError {
    fn from(error: misaki_rs::g2p::G2PError) -> Self {
        Self::Backend(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_are_removed_without_leaving_double_spaces() {
        assert_eq!(
            strip_bracketed_citations("As Smith argued [1]."),
            "As Smith argued."
        );
        assert_eq!(
            strip_bracketed_citations("[1] Intro text [citation needed] here."),
            "Intro text here."
        );
        assert_eq!(
            strip_bracketed_citations("An unclosed [bracket stays."),
            "An unclosed [bracket stays."
        );
    }

    #[test]
    fn vocabulary_ids_match_checked_in_upstream_copy() {
        let fixture: std::collections::BTreeMap<String, i64> =
            serde_json::from_str(include_str!("../tests/fixtures/kokoro_vocab.json")).unwrap();

        assert_eq!(fixture.len(), KOKORO_VOCAB.len());
        for (symbol, id) in fixture {
            let mut chars = symbol.chars();
            let symbol = chars.next().unwrap();
            assert!(chars.next().is_none(), "{symbol:?} is not one character");
            assert_eq!(token_id(symbol), Some(id), "wrong id for {symbol:?}");
        }
    }

    #[test]
    fn unknown_characters_are_not_sent_to_the_model() {
        assert_eq!(phoneme_tokens("hˈi❓"), vec![50, 156, 51]);
    }

    #[test]
    fn unknown_names_use_best_effort_phonemes() {
        let g2p = EnglishG2p::new();

        assert_eq!(g2p.phonemes("Knecht").unwrap(), "nˈɛkt");
        assert_eq!(g2p.phonemes("Castalia").unwrap(), "kæstˈAliə");
        assert_eq!(g2p.phonemes("Zaberwald").unwrap(), "zˈæbəɹwəld");
        assert_eq!(g2p.phonemes("Feuilleton").unwrap(), "fjˈuɪlˌɛtən");
        assert_eq!(g2p.phonemes("Bach").unwrap(), "bˈɑk");
        assert_eq!(g2p.phonemes("Mozart").unwrap(), "mˈOtsɑɹt");
        assert_eq!(g2p.phonemes("Amadeus").unwrap(), "æmˈædiəs");
        assert_eq!(g2p.phonemes("qzxwv").unwrap(), "kjˌuzˌiˈɛksdˌʌbəljˌuvˈi");
    }

    #[test]
    fn curly_apostrophes_match_straight_apostrophes() {
        let g2p = EnglishG2p::new();
        for (curly, straight) in [
            ("Smee’s", "Smee's"),
            ("it’s", "it's"),
            ("don’t", "don't"),
            ("James’s", "James's"),
            ("James’", "James'"),
            ("O’Neil", "O'Neil"),
        ] {
            assert_eq!(
                g2p.tokenize(curly).unwrap(),
                g2p.tokenize(straight).unwrap(),
                "{curly} diverged from {straight}"
            );
        }
    }

    #[test]
    fn curly_possessive_stays_one_timed_token() {
        let tokenized = EnglishG2p::new().tokenize("Mr. Smee’s coat hung.").unwrap();

        assert_eq!(tokenized.phonemes, "mˈɪstəɹ smˈiz kˈOt hˈʌŋ.");
        let smee = tokenized
            .tokens
            .iter()
            .find(|token| token.text == "Smee's")
            .expect("possessive token");
        assert_eq!(smee.phonemes, "smˈiz");
        assert!(!tokenized.tokens.iter().any(|token| token.text == "s"));
    }

    #[test]
    fn context_fixture_phonemizes_edge_cases() {
        let fixture = include_str!("../tests/fixtures/pronunciation/context-edge-cases.txt");
        let g2p = EnglishG2p::new();

        for line in fixture.lines().filter(|line| !line.trim().is_empty()) {
            let tokenized = g2p.tokenize(line).unwrap();
            for symbol in tokenized.phonemes.chars() {
                assert!(
                    token_id(symbol).is_some(),
                    "{line} produced unsupported symbol {symbol:?}"
                );
            }
            assert!(
                !tokenized
                    .tokens
                    .iter()
                    .any(|token| token.phonemes.contains('”')),
                "{line} produced a stray curly quote phoneme: {:?}",
                tokenized.tokens
            );
        }

        assert_eq!(
            g2p.phonemes("Mr. Smee’s coat hung by the door.").unwrap(),
            "mˈɪstəɹ smˈiz kˈOt hˈʌŋ bI ðə dˈɔɹ."
        );
    }

    #[test]
    fn unknown_names_keep_possessives_and_plurals() {
        let g2p = EnglishG2p::new();

        assert_eq!(g2p.phonemes("Knecht's").unwrap(), "nˈɛkts");
        assert_eq!(g2p.phonemes("Knechts").unwrap(), "nˈɛkts");
        assert_eq!(g2p.phonemes("Castalia's").unwrap(), "kæstˈAliəz");
        assert_eq!(g2p.phonemes("Zaberwald's").unwrap(), "zˈæbəɹwəldz");
        assert_eq!(g2p.phonemes("Feuilletons").unwrap(), "fjˈuɪlˌɛtənz");
        assert_eq!(g2p.phonemes("Bach's").unwrap(), "bˈɑks");
        assert_eq!(g2p.phonemes("Mozart's").unwrap(), "mˈOtsɑɹts");
    }

    #[test]
    fn acronyms_and_short_tokens_keep_letter_spelling() {
        let g2p = EnglishG2p::new();

        assert_eq!(g2p.phonemes("NASTENKA").unwrap(), "ˌɛnˌAˌɛstˌiˌiˌɛnkˌAˈA");
        assert_eq!(g2p.phonemes("PDFs").unwrap(), "pˌidˌiˈɛfs");
        assert_eq!(g2p.phonemes("AI").unwrap(), "ˈAˌI");
        assert_eq!(g2p.phonemes("qx").unwrap(), "kju ɛks");
    }

    #[test]
    fn best_effort_phonemes_are_in_the_kokoro_vocabulary() {
        let g2p = EnglishG2p::new();
        for text in [
            "Knecht",
            "Knecht's",
            "Castalia",
            "Zaberwald",
            "Feuilleton",
            "Bach",
            "Mozart",
            "Amadeus",
            "Nastenka's",
            "Zaberwald's",
            "NASTENKA",
            "PDFs",
            "qx",
        ] {
            let phonemes = g2p.phonemes(text).unwrap();
            for symbol in phonemes.chars() {
                assert!(
                    token_id(symbol).is_some(),
                    "{text} produced unsupported symbol {symbol:?} in {phonemes:?}"
                );
            }
        }
    }

    fn temp_root(label: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "ltmh-espeak-{label}-{}-{unique}",
            std::process::id()
        ))
    }

    #[test]
    fn fallback_data_is_prepared_lazily_on_first_oov_word() {
        let root = temp_root("lazy");
        let g2p = EnglishG2p::with_pronunciations_in(&PronunciationMap::default(), &root);

        assert!(!root.exists());
        assert_eq!(g2p.phonemes("hello").unwrap(), "həlˈO");
        assert!(!root.exists());

        assert_eq!(g2p.phonemes("Knecht").unwrap(), "nˈɛkt");
        assert!(
            root.join("espeak-ng-data")
                .join(ESPEAK_DATA_MARKER)
                .is_file()
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "prints OOV fallback cost for the manual measurement record"]
    fn measure_oov_fallback_cost() {
        let root = temp_root("measure");
        let started = std::time::Instant::now();
        let g2p = EnglishG2p::with_pronunciations_in(&PronunciationMap::default(), &root);
        let construct = started.elapsed();

        let started = std::time::Instant::now();
        let first = g2p.phonemes("Knecht").unwrap();
        let first_oov = started.elapsed();

        let started = std::time::Instant::now();
        let cached = g2p.phonemes("Knecht").unwrap();
        let cached_oov = started.elapsed();

        let started = std::time::Instant::now();
        let unique = g2p.phonemes("Zaberwald").unwrap();
        let unique_oov = started.elapsed();

        assert_eq!(first, cached);
        println!(
            "construct={construct:?} first_oov={first_oov:?} cached_oov={cached_oov:?} \
             unique_oov={unique_oov:?} (Zaberwald -> {unique})"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tokenize_keeps_source_text_and_phonemes_together() {
        let tokenized = EnglishG2p::new()
            .tokenize("\"I can't believe it,\" she said.")
            .unwrap();

        assert!(tokenized.tokens.iter().any(|token| token.text == "can't"));
        assert!(tokenized.tokens.iter().any(|token| token.text == "said"));
        assert!(tokenized.tokens.iter().any(|token| token.text == "."));
        assert_eq!(tokenized.phonemes, "“ˌI kˈænt bəlˈiv ɪt,” ʃi sˈɛd.");
    }

    fn mapped(text: &str) -> EnglishG2p {
        let (map, _) = PronunciationMap::parse(text).unwrap();
        EnglishG2p::with_pronunciations(&map)
    }

    #[test]
    fn mapped_names_override_best_effort_fallback_for_every_casing() {
        assert_ne!(EnglishG2p::new().phonemes("Nastenka").unwrap(), "nɑˈstɛnkə");
        let g2p = mapped("nastenka = Nah-STEN-kuh");

        assert_eq!(g2p.phonemes("Nastenka").unwrap(), "nɑˈstɛnkə");
        assert_eq!(g2p.phonemes("nastenka").unwrap(), "nɑˈstɛnkə");
        assert_eq!(g2p.phonemes("NASTENKA").unwrap(), "nɑˈstɛnkə");
    }

    #[test]
    fn mapped_name_keeps_source_text_and_timing_tokens() {
        let tokenized = mapped("nastenka = Nah-STEN-kuh")
            .tokenize("Nastenka waited.")
            .unwrap();

        assert!(
            tokenized
                .tokens
                .iter()
                .any(|token| token.text == "Nastenka")
        );
        assert!(tokenized.phonemes.starts_with("nɑˈstɛnkə "));
    }

    #[test]
    fn possessive_resolves_the_mapped_stem() {
        let tokenized = mapped("nastenka = Nah-STEN-kuh")
            .tokenize("Nastenka's coat.")
            .unwrap();

        assert!(
            tokenized
                .tokens
                .iter()
                .any(|token| token.text == "Nastenka's")
        );
        assert!(tokenized.phonemes.starts_with("nɑˈstɛnkəz"));
    }

    #[test]
    fn map_overrides_a_capitalized_dictionary_entry() {
        let default = EnglishG2p::new().phonemes("March").unwrap();
        let g2p = mapped("march = MAH-ree");

        assert_eq!(g2p.phonemes("March").unwrap(), "ˈmɑɹi");
        assert_eq!(g2p.phonemes("march").unwrap(), "ˈmɑɹi");
        assert_ne!(default, "ˈmɑɹi");
    }
}
