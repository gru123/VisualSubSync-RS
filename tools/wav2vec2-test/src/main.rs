use std::{fs, time::Instant};
use wav2vec2_rs::{
    alignment::viterbi::{forced_align_viterbi_cpu, gpu::forced_align_viterbi_gpu},
    AlignmentError, AlignmentInput, ForcedAlignerBuilder, SequenceAligner, Wav2Vec2Config,
};
mod time;
use wav2vec2_rs::pipeline::traits::{ForwardOutput, RuntimeBackend, RuntimeInferenceOutput};

struct DirectMlOutput;
impl RuntimeBackend for DirectMlOutput {
    fn device_label(&self) -> String {
        "DirectML".into()
    }
    fn infer(&self, audio: &[f32]) -> Result<ForwardOutput, AlignmentError> {
        let data = fs::read("cache/dml.raw").map_err(|source| AlignmentError::Io {
            context: "DirectML output",
            source,
        })?;
        let frames = audio.len().saturating_sub(400) / 320 + 1;
        if data.len() != frames * 46 * 4 {
            return Err(AlignmentError::InvalidInput {
                message: "Invalid Swedish CTC output".into(),
            });
        }
        let log_probs = data
            .chunks_exact(46 * 4)
            .map(|row| {
                row.chunks_exact(4)
                    .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
                    .collect()
            })
            .collect();
        Ok(ForwardOutput::Host(RuntimeInferenceOutput {
            log_probs,
            num_frames_t: frames,
            vocab_size: 46,
            dtype: "f32".into(),
        }))
    }
}
struct Compare(bool);
impl SequenceAligner for Compare {
    fn align_path(
        &self,
        p: &[Vec<f32>],
        tokens: &[usize],
    ) -> Result<Vec<(usize, usize)>, AlignmentError> {
        let start = Instant::now();
        let cpu = forced_align_viterbi_cpu(p, tokens);
        println!("Viterbi CPU: {:?}", start.elapsed());
        let start = Instant::now();
        if self.0 {
            return Ok(cpu);
        }
        if let Some(first) = forced_align_viterbi_gpu(p, tokens) {
            println!("Vulkan (incl. setup): {:?}", start.elapsed());
            let start = Instant::now();
            let second = forced_align_viterbi_gpu(p, tokens);
            println!("Vulkan (warm): {:?}", start.elapsed());
            if first == cpu && second.as_ref() == Some(&cpu) {
                println!("Vulkan = CPU. Export: Vulkan");
                return Ok(first);
            }
            eprintln!("Vulkan mismatch. Export: CPU");
        } else {
            eprintln!("Vulkan unavailable. Export: CPU");
        }
        Ok(cpu)
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = fs::read("cache/audio.raw")?;
    let input = AlignmentInput {
        sample_rate_hz: 16000,
        samples: bytes
            .chunks_exact(4)
            .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
            .collect(),
        normalized: None,
        transcript: fs::read_to_string("test.txt")?
            .trim_start_matches('\u{feff}')
            .trim()
            .to_owned(),
    };
    let start = Instant::now();
    let dml = std::env::args().any(|a| a == "--directml");
    let mut builder = ForcedAlignerBuilder::new(Wav2Vec2Config {
        model_path: "cache/model.safetensors".into(),
        config_path: "cache/config.json".into(),
        vocab_path: "cache/vocab.json".into(),
        ..Default::default()
    })
    .with_sequence_aligner(Box::new(Compare(dml)));
    if dml {
        builder = builder.with_runtime_backend(Box::new(DirectMlOutput));
    }
    let aligner = builder.build()?;
    println!(
        "Backend ready in {:?}. Audio: {:.2} s",
        start.elapsed(),
        input.samples.len() as f64 / 16000.
    );
    let result = aligner.align_profiled(&input)?;
    if !dml {
        println!(
            "Network CPU: {:.1} ms, total alignment incl. comparison: {:.1} ms",
            result.timings.forward_ms, result.timings.total_ms
        );
    }
    let mut srt = String::new();
    for (i, w) in result.output.words.iter().enumerate() {
        if w.end_ms <= w.start_ms {
            return Err("Invalid word timing".into());
        }
        let a = time::stamp(w.start_ms);
        let b = time::stamp(w.end_ms);
        println!("{a} - {b}  {}", w.word);
        srt.push_str(&format!("{}\r\n{a} --> {b}\r\n{}\r\n\r\n", i + 1, w.word));
    }
    if srt.is_empty() {
        return Err("No words aligned".into());
    }
    let name = if !dml {
        "words.srt"
    } else {
        "words-dml.srt"
    };
    fs::write(name, srt)?;
    Ok(())
}
