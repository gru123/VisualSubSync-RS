use std::sync::atomic::{AtomicU64, Ordering};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaveFilter {
    #[default]
    Off,
    BassCut,
    Speech,
    Phone,
}
impl WaveFilter {
    pub fn chain(self) -> &'static str {
        match self {
            Self::Off => "",
            Self::BassCut => "highpass=f=90:p=2",
            Self::Speech => "highpass=f=150:p=2,lowpass=f=5000:p=2",
            Self::Phone => "highpass=f=300:p=2,lowpass=f=3400:p=2",
        }
    }
}

pub const STEP: u64 = 10;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Channels {
    #[default]
    All,
    Center,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Peak {
    pub min: i16,
    pub max: i16,
}
impl Peak {
    fn sample(v: i16) -> Self {
        Self { min: v, max: v }
    }
    fn merge(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
    pub fn amplitude(self) -> u16 {
        self.min.unsigned_abs().max(self.max.unsigned_abs())
    }
}
pub fn normalization(data: &[Peak]) -> f32 {
    let max = data.iter().map(|p| p.amplitude()).max().unwrap_or(0);
    if max == 0 {
        return 1.;
    }
    let factor = 32768. / max as f32;
    if factor > 1.1 { factor } else { 1. }
}

// Scale once per track, including on cache hits. Exclude silence so long
// pauses do not change the percentile. Keep the original peak data intact.
pub fn display_scale(data: &[Peak], filter: WaveFilter) -> f32 {
    if filter == WaveFilter::Off {
        return normalization(data);
    }
    let mut counts = vec![0usize; 32769];
    for p in data {
        counts[p.amplitude() as usize] += 1;
    }
    let mut skip = (data.len() - counts[0]) / 200;
    for level in (1..counts.len()).rev() {
        if counts[level] > skip {
            return 32768. / level as f32;
        }
        skip -= counts[level];
    }
    1.
}

#[test]
fn filtered_display_ignores_isolated_transients() {
    let mut data = vec![Peak::sample(4096); 200];
    data[0] = Peak::sample(i16::MIN);
    data.extend(vec![Peak::default(); 1000]);
    assert_eq!(display_scale(&data, WaveFilter::Off), 1.);
    assert_eq!(display_scale(&data, WaveFilter::Speech), 8.);
    assert_eq!(display_scale(&data[200..], WaveFilter::Phone), 1.);
    assert_eq!(display_scale(&data[..1], WaveFilter::BassCut), 1.);
}

pub fn waveform(path: &Path) -> Result<Vec<Peak>, String> {
    generate(path, Channels::All, 0)
}

pub fn generate(path: &Path, mode: Channels, track: usize) -> Result<Vec<Peak>, String> {
    filtered(path, mode, track, WaveFilter::Off)
}
pub fn filtered(
    path: &Path,
    mode: Channels,
    track: usize,
    filter: WaveFilter,
) -> Result<Vec<Peak>, String> {
    filtered_progress(path, mode, track, filter, &AtomicU64::new(0))
}
pub fn filtered_progress(
    path: &Path,
    mode: Channels,
    track: usize,
    filter: WaveFilter,
    progress: &AtomicU64,
) -> Result<Vec<Peak>, String> {
    let wav = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"));
    if filter == WaveFilter::Off
        && track == 0
        && mode == Channels::All
        && wav
        && path.metadata().map_err(|e| e.to_string())?.len() < u32::MAX as u64
    {
        if let Ok(peaks) = read_wav(path, progress)
            && !peaks.is_empty()
        {
            return Ok(peaks);
        }
    }
    decode(path, mode, track, filter, progress)
}

pub fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
pub fn has_center(layout: &str) -> bool {
    matches!(
        layout,
        "3.0"
            | "3.1"
            | "4.0"
            | "4.1"
            | "5.0"
            | "5.0(side)"
            | "5.1"
            | "5.1(side)"
            | "6.0"
            | "6.1"
            | "6.1(back)"
            | "7.0"
            | "7.1"
            | "7.1(wide)"
            | "7.1(wide-side)"
            | "octagonal"
            | "hexagonal"
    ) || layout.split(['+', '(', ')']).any(|s| s == "FC")
}
fn decode(
    path: &Path,
    mode: Channels,
    track: usize,
    filter: WaveFilter,
    progress: &AtomicU64,
) -> Result<Vec<Peak>, String> {
    let probe = command("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            &format!("a:{track}"),
            "-show_entries",
            "stream=channels,channel_layout,sample_rate",
            "-of",
            "default=nw=1",
            "-i",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("Check that ffprobe is on your PATH. {e}"))?;
    let info = String::from_utf8_lossy(&probe.stdout);
    let field = |key: &str| {
        info.lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap_or("")
    };
    let mut channels = field("channels=").parse::<usize>().unwrap_or(0);
    let rate = field("sample_rate=").parse::<usize>().unwrap_or(0);
    if !probe.status.success() || !(1..=64).contains(&channels) || !(100..=768000).contains(&rate) {
        return Err("unable_to_read_audio_properties".into());
    }
    let mut cmd = command("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-i"]).arg(path).args([
        "-map",
        &format!("0:a:{track}"),
        "-vn",
    ]);
    let mut effects = Vec::new();
    if mode == Channels::Center {
        let layout = field("channel_layout=");
        let fc = has_center(layout);
        if !fc {
            return Err(format!(
                "No confirmed center channel ({channels} channels). Select All."
            ));
        }
        effects.push("pan=mono|c0=FC");
        channels = 1;
    }
    if filter != WaveFilter::Off {
        // Keep the cutoff below Nyquist even for low-rate source material.
        if rate <= 10000 {
            effects.push("aresample=16000");
        }
        effects.push(filter.chain());
    }
    if !effects.is_empty() {
        cmd.arg("-af").arg(effects.join(","));
    }
    let mut child = cmd
        .args(["-ar", &rate.to_string(), "-f", "s16le", "pipe:1"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Check that ffmpeg is on your PATH. {e}"))?;
    let result = pcm(child.stdout.take().unwrap(), rate, channels, progress);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("ffmpeg_could_not_read_the_audio".into());
    }
    result.map_err(|e| e.to_string())
}

// Keep channel samples interleaved. Averaging to mono would cancel opposite phases.
fn pcm(
    stream: impl Read,
    rate: usize,
    channels: usize,
    progress: &AtomicU64,
) -> std::io::Result<Vec<Peak>> {
    let mut reader = std::io::BufReader::with_capacity(128 * 1024, stream);
    let mut bytes = vec![0; rate.div_ceil(100) * channels * 2];
    let mut peaks = vec![];
    let mut remainder = 0;
    loop {
        remainder += rate;
        let size = remainder / 100 * channels * 2;
        remainder %= 100;
        let mut n = 0;
        while n < size {
            match reader.read(&mut bytes[n..size]) {
                Ok(0) => break,
                Ok(count) => n += count,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        if n % (channels * 2) != 0 {
            return Err(std::io::Error::other("incomplete_pcm_frame"));
        }
        if n == 0 {
            break;
        }
        let mut lo = i16::MAX;
        let mut hi = i16::MIN;
        for p in bytes[..n].chunks_exact(2) {
            let v = i16::from_le_bytes([p[0], p[1]]);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        peaks.push(Peak { min: lo, max: hi });
        progress.store(peaks.len() as u64 * STEP, Ordering::Relaxed);
        if n < size {
            break;
        }
    }
    if peaks.is_empty() {
        return Err(std::io::Error::other("no_audio_samples"));
    }
    Ok(peaks)
}

fn combine(peaks: &[Peak]) -> Peak {
    peaks
        .iter()
        .copied()
        .reduce(Peak::merge)
        .unwrap_or_default()
}
pub fn peak(peaks: &[Peak], start: u64, end: u64) -> Peak {
    // Round both pixel boundaries to the nearest peak as in TWAVDisplayer.
    let from = ((start + STEP / 2) / STEP) as usize;
    let to = (((end + STEP / 2) / STEP) as usize)
        .max(from + 1)
        .min(peaks.len());
    combine(peaks.get(from..to).unwrap_or_default())
}
pub fn overview(peaks: &[Peak]) -> Vec<Peak> {
    let n = peaks.len().min(2048);
    (0..n)
        .map(|i| combine(&peaks[i * peaks.len() / n..(i + 1) * peaks.len() / n]))
        .collect()
}
fn read_wav(path: &Path, progress: &AtomicU64) -> Result<Vec<Peak>, String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let rate = u64::from(spec.sample_rate) * u64::from(spec.channels);
    if rate == 0 {
        return Err("invalid_sample_rate".into());
    }
    let mut peaks = vec![];
    let mut push = |i: usize, v: f32| {
        let k = (i as u64 * 100 / rate) as usize;
        let value = Peak::sample((v * 32768.).round() as i16);
        if peaks.len() <= k {
            progress.store(k as u64 * STEP, Ordering::Relaxed);
            peaks.resize(k + 1, value)
        }
        peaks[k] = peaks[k].merge(value);
    };
    match spec.sample_format {
        hound::SampleFormat::Int => {
            let scale = 2f32.powi(spec.bits_per_sample as i32 - 1);
            for (i, s) in reader.samples::<i32>().enumerate() {
                push(i, s.map_err(|e| e.to_string())? as f32 / scale)
            }
        }
        hound::SampleFormat::Float => {
            for (i, s) in reader.samples::<f32>().enumerate() {
                push(i, s.map_err(|e| e.to_string())?)
            }
        }
    }
    Ok(peaks)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_hours_with_last_peak() {
        let mut peaks = vec![Peak::default(); 1_080_000];
        peaks[900_001] = Peak::sample(16384);
        peaks[1_079_999] = Peak::sample(32767);
        assert_eq!(peak(&peaks, 9_000_010, 9_000_020), Peak::sample(16384));
        assert_eq!(peak(&peaks, 10_799_990, 10_800_000), Peak::sample(32767));
        assert_eq!(peak(&peaks, 10_800_000, 10_800_100), Peak::default());
        assert_eq!(overview(&peaks).last(), Some(&Peak { min: 0, max: 32767 }));
    }
    #[test]
    fn partial_second() {
        let mut data = vec![0; 32002];
        data[32001] = 128;
        let peaks = pcm(&data[..], 16000, 1, &AtomicU64::new(0)).unwrap();
        assert_eq!(peaks.len(), 101);
        assert_eq!(peaks[100].min, i16::MIN);
    }
    #[test]
    #[ignore = "requires ffmpeg"]
    fn long_movie() {
        let path = std::env::temp_dir().join(format!("vss-long-{}.mkv", std::process::id()));
        let status = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=8000:cl=mono:d=10799",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=8000:duration=1",
                "-f",
                "lavfi",
                "-i",
                "color=black:s=32x32:r=1/10:d=10800",
                "-filter_complex",
                "[0:a][1:a]concat=n=2:v=0:a=1[a]",
                "-map",
                "[a]",
                "-map",
                "2:v",
                "-c:v",
                "ffv1",
                "-c:a",
                "flac",
            ])
            .arg(&path)
            .status()
            .unwrap();
        assert!(status.success());
        let result = waveform(&path);
        std::fs::remove_file(path).unwrap();
        let peaks = result.unwrap();
        assert_eq!(peaks.len(), 1_080_000);
        assert!(peak(&peaks, 10_799_500, 10_800_000).amplitude() > 3200);
        assert_eq!(peak(&peaks, 0, 9_000_000), Peak::default());
    }
}

#[test]
fn opposite_phase_and_linear_gain() {
    let peaks = pcm(&[0, 64, 0, 192][..], 48000, 2, &AtomicU64::new(0)).unwrap();
    assert_eq!(
        peaks[0],
        Peak {
            min: -16384,
            max: 16384
        }
    );
    assert_eq!(normalization(&peaks), 2.);
    assert_eq!(normalization(&[Peak::default()]), 1.);
    assert_eq!(normalization(&[Peak::sample(i16::MIN)]), 1.);
}

#[test]
#[ignore = "requires ffmpeg and ffprobe"]
fn isolate_center() {
    let path = std::env::temp_dir().join(format!("vss-surround-{}.wav", std::process::id()));
    let status=command("ffmpeg").args(["-v","error","-f","lavfi","-i","aevalsrc=0.8*sin(440*2*PI*t)|0|if(lt(t\\,0.5)\\,0\\,0.3*sin(500*2*PI*t))|0|0|0:d=1:s=48000:c=5.1"]).arg(&path).status().unwrap();
    assert!(status.success());
    let all = decode(&path, Channels::All, 0, WaveFilter::Off, &AtomicU64::new(0)).unwrap();
    let center = generate(&path, Channels::Center, 0).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(center.len(), 100);
    assert!(all[5].amplitude() > 25000);
    assert_eq!(center[5].amplitude(), 0);
    assert!((9500..10000).contains(&center[80].amplitude()));
    assert!(generate(&crate::test_media::MonoWav::new("mono-center").0, Channels::Center, 0).is_err());
}

#[test]
#[ignore = "requires ffmpeg and ffprobe"]
fn waveform_bands() {
    let path = std::env::temp_dir().join(format!("vss-bands-{}.wav", std::process::id()));
    assert!(command("ffmpeg").args(["-v","error","-f","lavfi","-i",r"aevalsrc=0.5*sin(2*PI*t*(40*lt(t\,1)+1000*between(t\,1\,2)+9000*gt(t\,2))):d=3:s=48000"]).arg(&path).status().unwrap().success());
    for filter in [
        WaveFilter::Off,
        WaveFilter::BassCut,
        WaveFilter::Speech,
        WaveFilter::Phone,
    ] {
        let data = filtered(&path, Channels::All, 0, filter).unwrap();
        assert_eq!(data.len(), 300);
        let [bass, mid, high] = [50, 150, 250].map(|i: usize| data[i].amplitude());
        println!("{filter:?} {bass} {mid} {high}");
        assert!(mid > 15000);
        assert_eq!(bass < 4000, filter != WaveFilter::Off);
        assert_eq!(
            high < 5000,
            matches!(filter, WaveFilter::Speech | WaveFilter::Phone)
        );
    }
    std::fs::remove_file(path).unwrap();
}
