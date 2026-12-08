use std::time::Instant;

use listentomyhomework::app_data::AppData;
use listentomyhomework::kokoro::resolve_intra_threads;
use listentomyhomework::pronunciation::PronunciationMap;
use listentomyhomework::tts_worker::{KokoroSynthesizer, SpeechSynthesizer};
use listentomyhomework::voice::DEFAULT_VOICE_BLEND;

const SAMPLE_RATE: f64 = 24_000.0;
const MIN_REAL_TIME_FACTOR: f64 = 2.0;
const BLOCKS: [&str; 3] = [
    "The morning train crossed the bridge while the river carried the last of the winter ice toward the sea. \
     Passengers watched the fields slide past and listened to the steady rhythm of the wheels.",
    "Every page in the old notebook held a different hand, as if the writer had changed with the seasons. \
     Some entries were careful and exact; others leaned forward as though they could not wait to finish.",
    "A quiet room, a warm lamp, and a book open at the right page: these were the small comforts that made \
     the long evening feel shorter and the coming week easier to face.",
];

#[test]
#[ignore = "requires downloaded Kokoro assets and a release build; see .agents/docs/manual-throughput.md"]
fn kokoro_sustains_two_times_real_time() {
    let data = AppData::resolve().expect("LISTENTOMYHOMEWORK_DATA_DIR must point at the assets");
    let threads = resolve_intra_threads(None);
    let mut synthesizer =
        KokoroSynthesizer::from_data_with_threads(&data, threads, &PronunciationMap::default())
            .expect("Kokoro assets must verify");

    // Warm the model and allocator once; the measured rounds are then steady
    // state rather than first-call overhead.
    synthesizer
        .synthesize(BLOCKS[0], DEFAULT_VOICE_BLEND, 1.0)
        .expect("warm-up synthesis must succeed");

    let mut best = 0.0_f64;
    for round in 1..=2 {
        let started = Instant::now();
        let mut audio_seconds = 0.0;

        for text in BLOCKS {
            let block = synthesizer
                .synthesize(text, DEFAULT_VOICE_BLEND, 1.0)
                .expect("synthesis must succeed");
            audio_seconds += block.waveform.len() as f64 / SAMPLE_RATE;
        }

        let wall_seconds = started.elapsed().as_secs_f64();
        let real_time_factor = audio_seconds / wall_seconds;
        println!(
            "threads={threads} round={round} audio={audio_seconds:.2}s wall={wall_seconds:.2}s rtf={real_time_factor:.2}x"
        );
        best = best.max(real_time_factor);
    }

    assert!(
        best >= MIN_REAL_TIME_FACTOR,
        "best real-time factor {best:.2}x is below the {MIN_REAL_TIME_FACTOR:.1}x budget"
    );
}
