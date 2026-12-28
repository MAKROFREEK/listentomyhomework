use std::fmt;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::g2p::{SpeechToken, token_id};
use crate::reading::word_ranges;

pub const SAMPLE_RATE: usize = 24_000;
/// One Kokoro duration frame is 600 samples at 24 kHz.
pub const FRAME_SAMPLES: usize = 600;

/// A word of the source text and when the synthesized block says it. Sample
/// offsets are relative to the start of the block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedWord {
    pub word: String,
    pub start_sample: usize,
    pub end_sample: usize,
    /// Character offsets in the source text, not bytes.
    pub source: Range<usize>,
}

impl TimedWord {
    pub fn start_seconds(&self) -> f64 {
        self.start_sample as f64 / SAMPLE_RATE as f64
    }

    pub fn end_seconds(&self) -> f64 {
        self.end_sample as f64 / SAMPLE_RATE as f64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimingError {
    DurationCount { expected: usize, actual: usize },
    NegativeDuration { index: usize, frames: i64 },
}

impl fmt::Display for TimingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DurationCount { expected, actual } => write!(
                formatter,
                "model returned {actual} duration values for {expected} input tokens"
            ),
            Self::NegativeDuration { index, frames } => {
                write!(formatter, "duration {index} is negative ({frames} frames)")
            }
        }
    }
}

impl std::error::Error for TimingError {}

#[derive(Debug)]
struct WordSpan {
    word: String,
    start_sample: usize,
    end_sample: usize,
}

#[derive(Debug)]
struct SourceWord {
    key: String,
    range: Range<usize>,
}

/// Map Kokoro's per-token duration frames onto the source text's words.
///
/// The leading pad token's frames are counted before the first phoneme. The
/// trailing pad is part of the audio but follows the last word. Punctuation is
/// kept in the word text but excluded from its start/end span.
pub fn word_timings(
    text: &str,
    tokens: &[SpeechToken],
    durations: &[i64],
) -> Result<Vec<TimedWord>, TimingError> {
    let (joined, leading) = joined_phonemes(tokens);
    let encoded: String = joined.trim().to_owned();
    let mut offsets = Vec::new();
    for (offset, symbol) in encoded.chars().enumerate() {
        if token_id(symbol).is_some() {
            offsets.push(offset);
        }
    }

    let expected = offsets.len() + 2;
    if durations.len() != expected {
        return Err(TimingError::DurationCount {
            expected,
            actual: durations.len(),
        });
    }
    for (index, &frames) in durations.iter().enumerate() {
        if frames < 0 {
            return Err(TimingError::NegativeDuration { index, frames });
        }
    }

    let mut frames = vec![None; encoded.chars().count()];
    let mut frame = durations[0] as usize;
    for (index, &offset) in offsets.iter().enumerate() {
        let count = durations[index + 1] as usize;
        frames[offset] = Some((frame, count));
        frame += count;
    }

    let spans = token_spans(tokens, &frames, leading);
    let words = words_from_spans(tokens, &spans);
    let ranges = source_ranges(text, &words);

    Ok(words
        .into_iter()
        .zip(ranges)
        .map(|(word, source)| TimedWord {
            word: word.word,
            start_sample: word.start_sample,
            end_sample: word.end_sample,
            source,
        })
        .collect())
}

/// The phoneme string written by the token stream, and the leading whitespace
/// trimmed before encoding.
fn joined_phonemes(tokens: &[SpeechToken]) -> (String, usize) {
    let mut joined = String::new();
    for token in tokens {
        joined.push_str(&token.phonemes);
        if token.whitespace {
            joined.push(' ');
        }
    }
    let leading = joined
        .chars()
        .take_while(|character| character.is_whitespace())
        .count();
    (joined, leading)
}

/// One span per token, in samples. A token with no phoneme in the Kokoro
/// vocabulary has no span and does not become a spoken word on its own.
fn token_spans(
    tokens: &[SpeechToken],
    frames: &[Option<(usize, usize)>],
    leading: usize,
) -> Vec<Option<(usize, usize)>> {
    let mut spans = vec![None; tokens.len()];
    let mut character = 0;

    for (index, token) in tokens.iter().enumerate() {
        let from = character;
        character += token.phonemes.chars().count();
        let to = character;
        if token.whitespace {
            character += 1;
        }
        if !token.text.chars().any(char::is_alphanumeric) {
            continue;
        }

        let start = from.saturating_sub(leading);
        let end = to.saturating_sub(leading);
        let mut first = None;
        let mut last = 0;
        for offset in start..end {
            let Some((frame, count)) = frames.get(offset).copied().flatten() else {
                continue;
            };
            first.get_or_insert(frame);
            last = frame + count;
        }
        if let Some(first) = first {
            spans[index] = Some((first * FRAME_SAMPLES, last * FRAME_SAMPLES));
        }
    }

    spans
}

/// Join source tokens into the text's own words. Everything up to a token
/// followed by whitespace is one word, so `well-known` and `Richard's,` stay
/// together. Punctuation contributes text but no timing.
fn words_from_spans(tokens: &[SpeechToken], spans: &[Option<(usize, usize)>]) -> Vec<WordSpan> {
    let mut words = Vec::new();
    let mut text = String::new();
    let mut span: Option<(usize, usize)> = None;

    for (index, token) in tokens.iter().enumerate() {
        text.push_str(&token.text);
        if let Some((start, end)) = spans[index] {
            span = Some(match span {
                Some((existing_start, existing_end)) => (existing_start, existing_end.max(end)),
                None => (start, end),
            });
        }

        if !token.whitespace && index + 1 < tokens.len() {
            continue;
        }
        if let Some((start, end)) = span.take()
            && !text.is_empty()
        {
            words.push(WordSpan {
                word: std::mem::take(&mut text),
                start_sample: start,
                end_sample: end,
            });
        } else {
            text.clear();
        }
        span = None;
    }

    words
}

/// Map spoken words back to the source text with an in-order longest common
/// subsequence. A mismatch run is spread across the source words it replaced,
/// so every word gets a monotonic range even when G2P expands a number or a
/// symbol into several spoken words.
fn source_ranges(text: &str, words: &[WordSpan]) -> Vec<Range<usize>> {
    let source = source_words(text);
    let keys: Vec<String> = words.iter().map(|word| word_key(&word.word)).collect();
    let word_count = keys.len();
    let source_count = source.len();
    let mut lcs = vec![vec![0_u32; source_count + 1]; word_count + 1];

    for word in (0..word_count).rev() {
        for source_index in (0..source_count).rev() {
            lcs[word][source_index] =
                if !keys[word].is_empty() && keys[word] == source[source_index].key {
                    lcs[word + 1][source_index + 1] + 1
                } else {
                    lcs[word + 1][source_index].max(lcs[word][source_index + 1])
                };
        }
    }

    let mut anchors = Vec::new();
    let (mut word, mut source_index) = (0, 0);
    while word < word_count && source_index < source_count {
        if !keys[word].is_empty()
            && keys[word] == source[source_index].key
            && lcs[word][source_index] == lcs[word + 1][source_index + 1] + 1
        {
            anchors.push((word, source_index));
            word += 1;
            source_index += 1;
        } else if lcs[word + 1][source_index] >= lcs[word][source_index + 1] {
            word += 1;
        } else {
            source_index += 1;
        }
    }
    anchors.push((word_count, source_count));

    let text_end = text.chars().count();
    let mut ranges = Vec::with_capacity(word_count);
    let (mut from_word, mut from_source) = (0, 0);

    for (anchor_word, anchor_source) in anchors {
        let words = anchor_word - from_word;
        let sources = anchor_source - from_source;

        for index in 0..words {
            if sources == 0 {
                let at = source
                    .get(from_source)
                    .map_or(text_end, |word| word.range.start);
                ranges.push(at..at);
                continue;
            }

            let first = from_source + index * sources / words;
            let last = from_source + ((index + 1) * sources).div_ceil(words) - 1;
            ranges.push(source[first].range.start..source[last].range.end);
        }

        if anchor_word < word_count {
            ranges.push(source[anchor_source].range.clone());
        }
        from_word = anchor_word + 1;
        from_source = anchor_source + 1;
    }

    ranges
}

fn source_words(text: &str) -> Vec<SourceWord> {
    word_ranges(text)
        .into_iter()
        .map(|range| SourceWord {
            key: word_key(&slice_chars(text, &range)),
            range,
        })
        .collect()
}

fn slice_chars(text: &str, range: &Range<usize>) -> String {
    text.chars()
        .skip(range.start)
        .take(range.end.saturating_sub(range.start))
        .collect()
}

fn word_key(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|character| character.is_alphanumeric())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g2p::{EnglishG2p, G2p, phoneme_tokens};
    use crate::reading::word_ranges;

    fn token(text: &str, whitespace: bool, phonemes: &str) -> SpeechToken {
        SpeechToken {
            text: text.to_owned(),
            whitespace,
            phonemes: phonemes.to_owned(),
        }
    }

    fn sentence_tokens() -> Vec<SpeechToken> {
        vec![
            token("The", true, "ðə"),
            token("cat", true, "kæt"),
            token("sat", true, "sæt"),
            token("on", true, "ɑn"),
            token("the", true, "ðə"),
            token("mat", false, "mæt"),
            token(".", true, "."),
        ]
    }

    fn durations(tokens: &[SpeechToken]) -> Vec<i64> {
        let phonemes: String = tokens
            .iter()
            .map(|token| {
                let mut text = token.phonemes.clone();
                if token.whitespace {
                    text.push(' ');
                }
                text
            })
            .collect();
        vec![2; phoneme_tokens(phonemes.trim()).len() + 2]
    }

    fn real_timings(text: &str) -> (Vec<TimedWord>, usize) {
        let tokenized = EnglishG2p::new().tokenize(text).unwrap();
        let frames = vec![2; phoneme_tokens(&tokenized.phonemes).len() + 2];
        let audio_samples = frames.iter().sum::<i64>() as usize * FRAME_SAMPLES;
        (
            word_timings(text, &tokenized.tokens, &frames).unwrap(),
            audio_samples,
        )
    }

    fn assert_invariants(words: &[TimedWord], audio_samples: usize) {
        for word in words {
            assert!(
                word.start_sample < word.end_sample,
                "{} has an empty span",
                word.word
            );
            assert!(
                word.end_sample <= audio_samples,
                "{} ends past the audio",
                word.word
            );
            assert!(
                word.source.start < word.source.end,
                "{} has an empty source range",
                word.word
            );
        }

        for pair in words.windows(2) {
            let gap = pair[1].start_sample - pair[0].end_sample;
            assert!(pair[0].end_sample <= pair[1].start_sample, "overlap");
            assert!(gap <= 20 * FRAME_SAMPLES, "unexpected gap of {gap} samples");
            assert!(pair[0].source.end <= pair[1].source.start, "source overlap");
        }
    }

    #[test]
    fn durations_map_to_words_with_the_leading_pad_first() {
        let tokens = sentence_tokens();
        let frames = durations(&tokens);
        let words = word_timings("The cat sat on the mat.", &tokens, &frames).unwrap();

        assert_eq!(
            words,
            vec![
                TimedWord {
                    word: "The".into(),
                    start_sample: 1_200,
                    end_sample: 3_600,
                    source: 0..3,
                },
                TimedWord {
                    word: "cat".into(),
                    start_sample: 4_800,
                    end_sample: 8_400,
                    source: 4..7,
                },
                TimedWord {
                    word: "sat".into(),
                    start_sample: 9_600,
                    end_sample: 13_200,
                    source: 8..11,
                },
                TimedWord {
                    word: "on".into(),
                    start_sample: 14_400,
                    end_sample: 16_800,
                    source: 12..14,
                },
                TimedWord {
                    word: "the".into(),
                    start_sample: 18_000,
                    end_sample: 20_400,
                    source: 15..18,
                },
                TimedWord {
                    word: "mat.".into(),
                    start_sample: 21_600,
                    end_sample: 25_200,
                    source: 19..23,
                },
            ]
        );
        assert_invariants(&words, 26_400);
    }

    #[test]
    fn quotes_contractions_and_punctuation_keep_source_ranges() {
        let text = "\"I can't believe it,\" she said.";
        let (words, audio_samples) = real_timings(text);

        assert_eq!(
            words
                .iter()
                .map(|word| word.word.as_str())
                .collect::<Vec<_>>(),
            vec!["\"I", "can't", "believe", "it,\"", "she", "said."]
        );
        assert_eq!(
            words
                .iter()
                .map(|word| word.source.clone())
                .collect::<Vec<_>>(),
            vec![0..2, 3..8, 9..16, 17..21, 22..25, 26..31]
        );
        assert_invariants(&words, audio_samples);
    }

    #[test]
    fn curly_possessives_map_to_one_source_word() {
        let text = "Mr. Smee’s coat hung.";
        let (words, audio_samples) = real_timings(text);

        assert_eq!(
            words
                .iter()
                .map(|word| word.word.as_str())
                .collect::<Vec<_>>(),
            vec!["Mr.", "Smee's", "coat", "hung."]
        );
        assert_eq!(
            words
                .iter()
                .map(|word| word.source.clone())
                .collect::<Vec<_>>(),
            vec![0..3, 4..10, 11..15, 16..21]
        );
        assert_invariants(&words, audio_samples);

        let text = "It’s James’ book.";
        let (words, audio_samples) = real_timings(text);
        assert_eq!(
            words
                .iter()
                .map(|word| word.word.as_str())
                .collect::<Vec<_>>(),
            vec!["It's", "James", "book."]
        );
        assert_eq!(
            words
                .iter()
                .map(|word| word.source.clone())
                .collect::<Vec<_>>(),
            vec![0..4, 5..11, 12..17]
        );
        assert_invariants(&words, audio_samples);
    }

    #[test]
    fn repeated_words_map_in_order() {
        let text = "the cat and the dog";
        let (words, audio_samples) = real_timings(text);

        assert_eq!(
            words
                .iter()
                .map(|word| word.word.as_str())
                .collect::<Vec<_>>(),
            vec!["the", "cat", "and", "the", "dog"]
        );
        assert_eq!(
            words
                .iter()
                .map(|word| word.source.clone())
                .collect::<Vec<_>>(),
            vec![0..3, 4..7, 8..11, 12..15, 16..19]
        );
        assert_invariants(&words, audio_samples);
    }

    #[test]
    fn source_ranges_cover_every_whitespace_word() {
        let text = "One two, three. Four!";
        let (words, _) = real_timings(text);
        let source = word_ranges(text);

        assert_eq!(words.len(), source.len());
        assert_eq!(
            words
                .iter()
                .map(|word| word.source.clone())
                .collect::<Vec<_>>(),
            source
        );
    }

    #[test]
    fn malformed_duration_counts_are_rejected() {
        let tokens = sentence_tokens();
        let error = word_timings("The cat.", &tokens, &[1, 2]).unwrap_err();

        assert!(matches!(error, TimingError::DurationCount { .. }));
    }

    #[test]
    fn negative_durations_are_rejected() {
        let tokens = sentence_tokens();
        let mut frames = durations(&tokens);
        frames[1] = -1;
        let error = word_timings("The cat sat on the mat.", &tokens, &frames).unwrap_err();

        assert!(matches!(
            error,
            TimingError::NegativeDuration {
                index: 1,
                frames: -1
            }
        ));
    }
}
