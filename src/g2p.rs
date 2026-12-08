use std::borrow::Cow;
use std::error::Error;
use std::fmt;

use misaki_rs::fallback::FallbackError;
use misaki_rs::lexicon::PhonemeEntry;
use misaki_rs::{Fallback, G2P, Language};

use crate::pronunciation::PronunciationMap;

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
        Self::with_language(Language::EnglishUS)
    }

    pub fn with_language(language: Language) -> Self {
        let mut inner = G2P::with_fallback(language, Some(Box::new(SpellOut)));
        // The spelling fallback always returns phonemes; leave no `❓` behind.
        inner.unk = String::new();
        Self { inner }
    }

    /// Builds the G2P with reader-supplied names overriding the dictionary.
    /// Both the lowercased key and its capitalized form are inserted, because
    /// misaki checks an exact key before it checks the case variant: a real
    /// key such as `March` would otherwise shadow the reader's mapping.
    pub fn with_pronunciations(pronunciations: &PronunciationMap) -> Self {
        let mut g2p = Self::new();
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
    fn unknown_words_spell_their_letters() {
        assert_eq!(
            EnglishG2p::new().phonemes("qzxwv").unwrap(),
            "kju zi ɛks dʌbəlju vi"
        );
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
    fn mapped_names_replace_spell_out_for_every_casing() {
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
