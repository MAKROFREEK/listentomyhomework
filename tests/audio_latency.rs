use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use listentomyhomework::app_data::AppData;
use listentomyhomework::audio_cache::AudioCache;
use listentomyhomework::audio_output::AudioOutput;
use listentomyhomework::playback_session::{PlaybackBlock, PlaybackPlayer, StartTarget};
use listentomyhomework::tts::{self, CacheKey};
use listentomyhomework::tts_worker::{KokoroSynthesizer, TtsWorker};
use listentomyhomework::voice::DEFAULT_VOICE_BLEND;

const CONTENT_HASH: &str = "audio-latency-bench-v1";
const COLD_BUDGET: Duration = Duration::from_millis(1_500);
const CACHED_BUDGET: Duration = Duration::from_millis(150);
const PARAGRAPHS: [&str; 3] = [
    "The quick brown fox jumps over the lazy dog. It keeps running through the quiet forest until the sun goes down.",
    "A second paragraph gives the playback queue somewhere to continue after the first block.",
    "The final paragraph closes the small benchmark document.",
];

#[test]
#[ignore = "requires downloaded Kokoro assets, a release build, and an audio device; see .agents/docs/manual-latency.md"]
fn cold_and_cached_first_audio_latency() {
    let data = AppData::resolve().expect("LISTENTOMYHOMEWORK_DATA_DIR must point at the assets");
    let cache_root = temp_root("audio-latency");
    let schedule = schedule();
    let target = StartTarget {
        paragraph: 0,
        source: None,
    };

    let total_started = Instant::now();
    let audio_started = Instant::now();
    let output = AudioOutput::open().expect("an audio output device is required");
    let audio_open = audio_started.elapsed();

    let model_started = Instant::now();
    let synthesizer = KokoroSynthesizer::from_data(&data).expect("Kokoro assets must verify");
    let model_load = model_started.elapsed();
    let worker = TtsWorker::spawn(synthesizer, AudioCache::new(&cache_root));
    let mut player = PlaybackPlayer::new(worker, output);

    let cold_start = start_and_wait(&mut player, &schedule, target, Duration::from_secs(120));
    let cold_total = total_started.elapsed();

    let first_key = CacheKey::new(
        CONTENT_HASH,
        &schedule[0].text,
        DEFAULT_VOICE_BLEND,
        100,
        "",
    );
    assert!(
        AudioCache::new(&cache_root)
            .read_block(&first_key)
            .is_some(),
        "the cold run must populate the first block before cached timing"
    );

    let mut cached = Vec::new();
    for _ in 0..5 {
        cached.push(start_and_wait(
            &mut player,
            &schedule,
            target,
            Duration::from_secs(10),
        ));
    }
    cached.sort();
    let cached_median = cached[cached.len() / 2];
    let cached_max = *cached.last().unwrap();

    println!(
        "audio open={} model load={} cold start-to-audio={} cold total={}",
        millis(audio_open),
        millis(model_load),
        millis(cold_start),
        millis(cold_total),
    );
    println!(
        "cold  PASS={} budget={} measured={}",
        cold_total <= COLD_BUDGET,
        millis(COLD_BUDGET),
        millis(cold_total),
    );
    println!(
        "cached runs={:?} median={} max={} PASS={} budget={}",
        cached
            .iter()
            .map(|elapsed| millis(*elapsed))
            .collect::<Vec<_>>(),
        millis(cached_median),
        millis(cached_max),
        cached_max <= CACHED_BUDGET,
        millis(CACHED_BUDGET),
    );

    drop(player);
    let _ = std::fs::remove_dir_all(cache_root);
}

fn start_and_wait(
    player: &mut PlaybackPlayer,
    schedule: &[PlaybackBlock],
    target: StartTarget,
    timeout: Duration,
) -> Duration {
    let started = Instant::now();
    player.start(
        CONTENT_HASH,
        schedule.to_vec(),
        target,
        DEFAULT_VOICE_BLEND,
        100,
        "",
    );

    // `AudioOutput::clear` is asynchronous. Wait for the previous position to
    // reset so the next positive position belongs to this run.
    while player.position_seconds() > 0.0 {
        assert!(
            started.elapsed() <= timeout,
            "audio output did not reset the position within {timeout:?}"
        );
        thread::sleep(Duration::from_millis(1));
    }

    loop {
        player.poll().expect("playback must not fail");
        if player.position_seconds() > 0.0 {
            return started.elapsed();
        }
        assert!(
            started.elapsed() <= timeout,
            "no audio was consumed within {timeout:?}"
        );
        thread::sleep(Duration::from_millis(1));
    }
}

fn schedule() -> Vec<PlaybackBlock> {
    let mut schedule = Vec::new();
    for (paragraph, text) in PARAGRAPHS.iter().enumerate() {
        for block in tts::segment(text) {
            schedule.push(PlaybackBlock::new(paragraph, block));
        }
    }
    schedule
}

fn temp_root(label: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("ltmh-{label}-{}-{unique}", std::process::id()))
}

fn millis(duration: Duration) -> String {
    format!("{:.1} ms", duration.as_secs_f64() * 1_000.0)
}
