use std::time::Instant;

use listentomyhomework::app_data::AppData;
use listentomyhomework::audio_cache::AudioCache;
use listentomyhomework::tts_worker::{KokoroSynthesizer, TtsRequest, TtsWorker};
use listentomyhomework::voice::DEFAULT_VOICE_BLEND;

#[test]
#[ignore = "requires downloaded Kokoro assets; see .agents/docs/manual-kokoro-smoke.md"]
fn a_real_block_is_synthesized_cached_and_replayed() {
    let data = AppData::resolve().expect("LISTENTOMYHOMEWORK_DATA_DIR must point at the assets");
    let cache_root = data.root.join("cache/audio-smoke");
    let cache = AudioCache::new(&cache_root);
    let worker = TtsWorker::spawn(KokoroSynthesizer::from_data(&data).unwrap(), cache.clone());
    let request = TtsRequest::new(
        "tts-worker-smoke",
        "The quick brown fox jumps over the lazy dog.",
        "af_alloy",
        100,
        "",
    );

    let started = Instant::now();
    let first = worker.request(request.clone()).wait().unwrap();
    let synth_elapsed = started.elapsed();

    assert!(!first.cache_hit);
    assert!(first.audio.starts_with(b"fLaC"));
    assert!(first.timing.len() >= 8, "timing: {:?}", first.timing);

    let mut reader = claxon::FlacReader::new(std::io::Cursor::new(&first.audio)).unwrap();
    assert_eq!(reader.streaminfo().sample_rate, 24_000);
    assert_eq!(reader.streaminfo().channels, 1);
    let samples = reader.samples().count();
    assert!(samples > 0);
    assert!(first.timing.iter().all(|word| word.end_sample <= samples));

    let started = Instant::now();
    let second = worker.request(request).wait().unwrap();
    let hit_elapsed = started.elapsed();

    assert!(second.cache_hit);
    assert_eq!(first.audio, second.audio);
    assert_eq!(first.timing, second.timing);
    println!(
        "synth={synth_elapsed:?} cache hit={hit_elapsed:?} samples={samples} words={}",
        first.timing.len()
    );

    let blended = worker
        .request(TtsRequest::new(
            "tts-worker-smoke-blend",
            "The quick brown fox jumps over the lazy dog.",
            DEFAULT_VOICE_BLEND,
            100,
            "",
        ))
        .wait()
        .unwrap();

    assert!(!blended.cache_hit);
    assert!(blended.audio.starts_with(b"fLaC"));
    assert!(blended.timing.len() >= 8, "timing: {:?}", blended.timing);

    let long = "qzxwv ".repeat(100);
    let long_block = worker
        .request(TtsRequest::new(
            "tts-worker-smoke-long",
            &long,
            "af_heart",
            100,
            "",
        ))
        .wait()
        .unwrap();

    assert!(long_block.audio.starts_with(b"fLaC"));
    assert!(
        long_block.timing.len() >= 50,
        "long block timing: {}",
        long_block.timing.len()
    );

    let _ = std::fs::remove_dir_all(&cache_root);
}
