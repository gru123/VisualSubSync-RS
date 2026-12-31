pub mod audio;
pub mod srt;
pub mod web;
pub use audio::waveform;
#[cfg(test)]
mod test_media;
#[test]
fn wav_stereo_peaks() {
    let path = std::env::temp_dir().join(format!("vss-test-{}.wav", std::process::id()));
    let mut w = hound::WavWriter::create(
        &path,
        hound::WavSpec {
            channels: 2,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for i in 0..320 {
        w.write_sample(match i {
            1 => -16384i16,
            160 => 8192,
            _ => 0,
        })
        .unwrap()
    }
    w.finalize().unwrap();
    let result = waveform(&path);
    std::fs::remove_file(path).unwrap();
    let peaks = result.unwrap();
    assert_eq!(peaks[0].min, -16384);
    assert_eq!(peaks[1].max, 8192);
}

#[test]
fn waveform_matches_subtitle_timing() {
    let cues = srt::parse(test_media::SUBTITLES).unwrap();
    let wav = test_media::MonoWav::new("timing");
    let peaks = waveform(&wav.0).unwrap();
    assert_eq!(peaks.len(), 700);
    assert_eq!(cues.len(), 3);
    for (i, p) in peaks.into_iter().enumerate() {
        let time = i as u64 * 10;
        assert_eq!(
            p.amplitude() > 0,
            cues.iter().any(|cue| cue.0 <= time && time < cue.1)
        )
    }
}
pub mod ass;
pub mod media;
pub mod peak_cache;
