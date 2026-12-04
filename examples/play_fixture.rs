use std::thread::sleep;
use std::time::Duration;

use hound::WavReader;
use listentomyhomework::audio_output::AudioOutput;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut reader = WavReader::open("tests/fixtures/audio/tone.wav")?;
    let spec = reader.spec();
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / f32::from(i16::MAX))
        .collect();

    let output = AudioOutput::open()?;
    output.load(samples, spec.sample_rate, spec.channels);
    output.play();

    sleep(Duration::from_millis(600));
    output.pause();
    sleep(Duration::from_millis(500));
    output.resume();
    sleep(Duration::from_millis(600));

    Ok(())
}
