use hound::WavReader;
use listentomyhomework::playback::PlaybackQueue;

#[test]
fn wav_fixture_fills_the_prebuffer_before_playback() {
    let mut reader = WavReader::open("tests/fixtures/audio/tone.wav").unwrap();
    let spec = reader.spec();
    assert_eq!(spec.sample_rate, 24_000);
    assert_eq!(spec.channels, 1);
    assert_eq!(spec.bits_per_sample, 16);

    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / f32::from(i16::MAX))
        .collect();
    let quarter = spec.sample_rate as usize / 4;
    let mut queue = PlaybackQueue::new(spec.sample_rate, spec.channels);

    queue.push(&samples[..quarter]);
    queue.play();
    assert!(!queue.is_playing());

    queue.push(&samples[quarter..]);
    assert!(queue.is_playing());

    let mut output = vec![0.0; 128];
    queue.fill(&mut output);
    assert!(output.iter().any(|sample| *sample != 0.0));
}
