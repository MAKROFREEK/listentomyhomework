use listentomyhomework::app_data::AppData;
use listentomyhomework::tts_worker::{KokoroSynthesizer, SpeechSynthesizer};

const SAMPLE_RATE: f32 = 24_000.0;
const TEXT: &str = "The cat sat on the mat.";

#[test]
#[ignore = "requires downloaded Kokoro assets; see .agents/docs/manual-speed.md"]
fn kokoro_speed_keeps_pitch_stable() {
    let data = AppData::resolve().expect("LISTENTOMYHOMEWORK_DATA_DIR must point at the assets");
    let mut synthesizer = KokoroSynthesizer::from_data(&data).unwrap();
    let mut pitches = Vec::new();

    for speed in [0.5_f32, 1.0, 2.0] {
        let block = synthesizer.synthesize(TEXT, "af_alloy", speed).unwrap();
        let pitch = median_pitch(&block.waveform);
        println!(
            "speed={speed:.2} seconds={:.3} pitch={pitch:.1}Hz",
            block.waveform.len() as f32 / SAMPLE_RATE
        );
        pitches.push(pitch);
    }

    let baseline = pitches[1];
    for (speed, pitch) in [0.5_f32, 1.0, 2.0].into_iter().zip(&pitches) {
        assert!(
            (pitch - baseline).abs() / baseline < 0.05,
            "speed {speed} shifted pitch from {baseline:.1} Hz to {pitch:.1} Hz"
        );
    }
}

fn median_pitch(samples: &[f32]) -> f32 {
    const FRAME: usize = 2_048;
    const HOP: usize = 512;
    let mut pitches = Vec::new();

    for start in (0..samples.len().saturating_sub(FRAME)).step_by(HOP) {
        if let Some(pitch) = frame_pitch(&samples[start..start + FRAME]) {
            pitches.push(pitch);
        }
    }

    pitches.sort_by(f32::total_cmp);
    pitches.get(pitches.len() / 2).copied().unwrap_or_default()
}

fn frame_pitch(frame: &[f32]) -> Option<f32> {
    let mean = frame.iter().sum::<f32>() / frame.len() as f32;
    let centered: Vec<f32> = frame.iter().map(|sample| sample - mean).collect();
    let energy: f32 = centered.iter().map(|sample| sample * sample).sum();
    if energy <= 1e-6 {
        return None;
    }

    let min_lag = (SAMPLE_RATE / 600.0) as usize;
    let max_lag = (SAMPLE_RATE / 80.0) as usize;
    let mut best = (0.0_f32, 0_usize);

    for lag in min_lag..max_lag.min(centered.len() / 2) {
        let correlation: f32 = centered[..centered.len() - lag]
            .iter()
            .zip(&centered[lag..])
            .map(|(a, b)| a * b)
            .sum();
        let score = correlation / energy;
        if score > best.0 {
            best = (score, lag);
        }
    }

    (best.0 > 0.25).then_some(SAMPLE_RATE / best.1 as f32)
}
