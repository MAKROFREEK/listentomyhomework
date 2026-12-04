use std::time::Instant;

use listentomyhomework::app_data::AppData;
use listentomyhomework::kokoro::{KokoroModel, SynthesisRequest, load_voice_row};
use listentomyhomework::model_assets::ModelStore;

/// Phoneme ids for the first words of the upstream Kokoro usage example.
/// These bypass G2P until ticket 25 lands.
const SMOKE_TOKENS: [i64; 16] = [
    50, 157, 43, 135, 16, 53, 135, 46, 16, 43, 102, 16, 56, 156, 57, 135,
];

#[test]
#[ignore = "requires downloaded Kokoro assets; see .agents/docs/manual-kokoro-smoke.md"]
fn fixed_input_returns_waveform_and_durations() {
    let data = AppData::resolve().expect("LISTENTOMYHOMEWORK_DATA_DIR must point at the assets");
    let store = ModelStore::from_app_data(&data);
    let style = load_voice_row(
        &data.models.join("kokoro/voices/af_alloy.bin"),
        SMOKE_TOKENS.len(),
    )
    .unwrap();
    let load_started = Instant::now();
    let mut model = KokoroModel::load(&store).unwrap();
    let load_elapsed = load_started.elapsed();

    let synth_started = Instant::now();
    let result = model
        .synthesize(&SynthesisRequest {
            tokens: SMOKE_TOKENS.to_vec(),
            style,
            speed: 1.0,
        })
        .unwrap();
    let synth_elapsed = synth_started.elapsed();

    println!(
        "load={load_elapsed:?} synth={synth_elapsed:?} seconds={:.3} samples={} durations={:?}",
        result.seconds(),
        result.samples(),
        result.durations
    );

    assert_eq!(result.durations.len(), SMOKE_TOKENS.len() + 2);
    assert!(!result.waveform.is_empty());
    assert!(result.waveform.iter().all(|sample| sample.is_finite()));
    assert_eq!(
        result.samples(),
        result.durations.iter().sum::<i64>() as usize * 600
    );
    assert!(result.seconds() > 0.1);
}
