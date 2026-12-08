use listentomyhomework::g2p::{EnglishG2p, G2p, phoneme_tokens, token_id};

fn fixtures() -> Vec<(String, String)> {
    let value: serde_json::Value = serde_json::from_str(include_str!("fixtures/g2p.json")).unwrap();
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                case["text"].as_str().unwrap().to_owned(),
                case["phonemes"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn english_phoneme_fixtures_are_stable() {
    let g2p = EnglishG2p::new();
    for (text, expected) in fixtures() {
        assert_eq!(g2p.phonemes(&text).unwrap(), expected, "text: {text}");
    }
}

#[test]
fn token_ids_follow_the_fixture_phonemes() {
    let g2p = EnglishG2p::new();
    for (text, phonemes) in fixtures() {
        assert_eq!(g2p.tokens(&text).unwrap(), phoneme_tokens(&phonemes));
    }
}

#[test]
fn every_fixture_character_is_in_the_kokoro_vocabulary() {
    for (_, phonemes) in fixtures() {
        for symbol in phonemes.chars() {
            assert!(token_id(symbol).is_some(), "missing {symbol:?}");
        }
    }
}
