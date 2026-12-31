//! Small, deterministic test inputs. Each test owns its temporary file.
pub const SUBTITLES: &str = "1
00:00:01,000 --> 00:00:02,000
First

2
00:00:02,500 --> 00:00:03,500
Second

3
00:00:04,000 --> 00:00:06,000
Third
and last
";

pub struct MonoWav(pub std::path::PathBuf);

impl MonoWav {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("vss-{name}-{}.wav", std::process::id()));
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                sample_rate: 8000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        // Keep the audio timeline independent of the subtitle parser.
        for ms in 0..7000 {
            let level = if matches!(ms, 1000..2000 | 2500..3500 | 4000..6000) {
                8192i16
            } else {
                0
            };
            for _ in 0..4 {
                writer.write_sample(level).unwrap();
                writer.write_sample(-level).unwrap();
            }
        }
        writer.finalize().unwrap();
        Self(path)
    }
}
impl Drop for MonoWav {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
