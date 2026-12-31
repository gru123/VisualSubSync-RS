use crate::audio::command;
use std::path::Path;
#[derive(Clone, Debug)]
pub struct Track {
    pub label: String,
    pub codec: String,
    pub center: bool,
    pub channels: Option<u64>,
}
impl Track {
    pub fn display_label(&self, unit: &str) -> String {
        if let Some(n) = self.channels {
            return self
                .label
                .replacen(&format!(" · {n} ch"), &format!(" · {n} {}", unit), 1);
        }
        self.label.clone()
    }
    pub fn extension(&self) -> Option<&'static str> {
        match self.codec.as_str() {
            "ass" | "ssa" => Some("ass"),
            "webvtt" => Some("vtt"),
            "subrip" | "srt" | "mov_text" | "text" => Some("srt"),
            _ => None,
        }
    }
}
#[derive(Clone, Default)]
pub struct Streams {
    pub duration_ms: u64,
    pub fps: Option<Fps>,
    pub video: bool,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub video_codec: Option<String>,
    pub aspect: Option<f32>,
    pub video_10bit: bool,
    pub audio: Vec<Track>,
    pub subtitles: Vec<Track>,
}
fn display_ratio(s: &serde_json::Value) -> Option<f32> {
    let (a, b) = s["display_aspect_ratio"]
        .as_str()
        .and_then(|r| r.split_once(':'))
        .and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?)))
        .filter(|&(a, b)| a > 0 && b > 0)
        .or_else(|| Some((s["width"].as_u64()?, s["height"].as_u64()?)))?;
    if a == 0 || b == 0 {
        return None;
    }
    let rotated = s["side_data_list"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|d| {
            d["rotation"]
                .as_i64()
                .is_some_and(|r| r.rem_euclid(180) == 90)
        });
    Some(if rotated {
        b as f32 / a as f32
    } else {
        a as f32 / b as f32
    })
}
pub fn probe(path: &Path) -> Result<Streams, String> {
    let result = command("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_type,codec_name,pix_fmt,width,height,display_aspect_ratio,channels,channel_layout,avg_frame_rate,r_frame_rate:stream_side_data=rotation:stream_disposition=attached_pic:stream_tags=language,title",
            "-of",
            "json",
            "-i",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("Check that ffprobe is on your PATH. {e}"))?;
    if !result.status.success() {
        return Err("unable_to_read_video_tracks".into());
    }
    let doc: serde_json::Value =
        serde_json::from_slice(&result.stdout).map_err(|e| e.to_string())?;
    let mut streams = Streams::default();
    streams.duration_ms = doc["format"]["duration"]
        .as_str()
        .and_then(|v| v.parse::<f64>().ok())
        .map(|s| (s * 1000.).round() as u64)
        .unwrap_or_default();
    for s in doc["streams"].as_array().ok_or("no_tracks_found")? {
        let list = match s["codec_type"].as_str() {
            Some("video") if !streams.video && s["disposition"]["attached_pic"] != 1 => {
                streams.video = true;
                streams.width = s["width"].as_u64();
                streams.height = s["height"].as_u64();
                streams.video_codec = s["codec_name"].as_str().map(str::to_owned);
                streams.aspect = display_ratio(s);
                streams.video_10bit =
                    matches!(s["pix_fmt"].as_str(), Some("yuv420p10le" | "p010le"));
                streams.fps = ["avg_frame_rate", "r_frame_rate"]
                    .iter()
                    .find_map(|k| Fps::parse(s[*k].as_str()?));
                continue;
            }
            Some("audio") => &mut streams.audio,
            Some("subtitle") => &mut streams.subtitles,
            _ => continue,
        };
        let codec = s["codec_name"].as_str().unwrap_or("?").to_owned();
        let lang = s["tags"]["language"].as_str().unwrap_or("und");
        let title = s["tags"]["title"].as_str().unwrap_or("");
        let channels = s["channels"].as_u64();
        let ch = channels.map(|n| format!(" · {n} ch")).unwrap_or_default();
        let label = format!("{} · {lang} · {codec}{ch} {title}", list.len() + 1);
        list.push(Track {
            label,
            codec,
            channels,
            center: channels.unwrap_or(0) > 2
                && crate::audio::has_center(s["channel_layout"].as_str().unwrap_or("")),
        });
    }
    Ok(streams)
}

pub fn extract(path: &Path, index: usize, track: &Track) -> Result<String, String> {
    let ext = track
        .extension()
        .ok_or("this_track_does_not_contain_text_subtitles")?;
    let mut cmd = command("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args(["-map", &format!("0:s:{index}")]);
    if matches!(track.codec.as_str(), "ass" | "webvtt") {
        cmd.args(["-c:s", "copy"]);
    }
    let out = cmd
        .args(["-f", if ext == "vtt" { "webvtt" } else { ext }, "pipe:1"])
        .output()
        .map_err(|e| format!("ffmpeg • {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("could_not_extract_subtitles".into());
    }
    String::from_utf8(out.stdout).map_err(|_| "invalid_subtitle_encoding".into())
}

#[test]
#[ignore = "requires ffmpeg and ffprobe"]
fn containers() {
    use crate::{ass::Ass, audio::Channels, peak_cache, srt};
    let dir = std::env::temp_dir().join(format!("vss-media-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let srt = dir.join("sample.srt");
    std::fs::write(&srt, crate::test_media::SUBTITLES).unwrap();
    let sub = dir.join("sample.ass");
    std::fs::write(&sub,"[Script Info]\nScriptType: v4.00+\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.10,0:00:00.90,Default,Anna,0,0,0,,Witaj\n").unwrap();
    for (ext, codec) in [("mkv", "ass"), ("mp4", "mov_text")] {
        let path = dir.join(format!("test.{ext}"));
        assert!(
            command("ffmpeg")
                .args([
                    "-y",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "anullsrc=r=16000:cl=stereo:d=1",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=600:duration=1,pan=5.1|FC=c0",
                    "-i"
                ])
                .arg(&sub)
                .arg("-i")
                .arg(&srt)
                .args([
                    "-f",
                    "lavfi",
                    "-i",
                    "color=size=64x64:rate=25:duration=1",
                    "-map",
                    "4:v",
                    "-c:v",
                    "mpeg4",
                    "-map",
                    "0:a",
                    "-map",
                    "1:a",
                    "-map",
                    "2:s",
                    "-map",
                    "3:s",
                    "-metadata:s:a:1",
                    "language=pol",
                    "-c:a",
                    "aac",
                    "-c:s",
                    codec
                ])
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let streams = probe(&path).unwrap();
        assert_eq!(streams.fps.unwrap().value(), 25.);
        assert_eq!(streams.audio.len(), 2);
        assert_eq!(streams.aspect, Some(1.));
        assert_eq!(streams.audio[0].channels, Some(2));
        assert_eq!(streams.audio[1].channels, Some(6));
        assert!(!streams.audio[0].center);
        assert!(streams.audio[1].center);
        assert!(streams.audio[1].label.contains("pol"));
        assert_eq!(streams.subtitles.len(), 2);
        let first = extract(&path, 0, &streams.subtitles[0]).unwrap();
        let second = extract(&path, 1, &streams.subtitles[1]).unwrap();
        if ext == "mkv" {
            let (_, rows) = Ass::parse(&first).unwrap();
            assert_eq!(rows[0].3.as_ref().unwrap().actor, "Anna");
            assert_eq!(Ass::parse(&second).unwrap().1.len(), 3);
        } else {
            assert!(srt::parse(&first).unwrap()[0].2.contains("Witaj"));
            assert_eq!(srt::parse(&second).unwrap().len(), 3);
        }
        let a = peak_cache::load(&path, Channels::All, 0).unwrap();
        let b = peak_cache::load(&path, Channels::All, 1).unwrap();
        assert_eq!(a[30].amplitude(), 0);
        assert!(b[30].amplitude() > 1000);
        assert_eq!(b, peak_cache::load(&path, Channels::All, 1).unwrap());
    }
    assert_eq!(
        std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "peak"))
            .count(),
        4
    );
    for entry in std::fs::read_dir(&dir).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[derive(Clone, Copy, Debug)]
pub struct Fps(u64, u64);
impl Fps {
    pub fn parse(raw: &str) -> Option<Self> {
        let (a, b) = raw.split_once('/')?;
        let (n, d) = (a.parse::<u32>().ok()? as u64, b.parse::<u32>().ok()? as u64);
        if d == 0 || n < d || n > 1000 * d {
            return None;
        }
        // Some containers store the rounded NTSC label as a fraction.
        for nominal in [24000, 30000, 60000, 120000] {
            if n * 1_000_000 == d * nominal * 999 {
                return Some(Self(nominal, 1001));
            }
        }
        Some(Self(n, d))
    }
    pub fn ratio(self) -> (u64, u64) {
        (self.0, self.1)
    }
    pub fn value(self) -> f64 {
        self.0 as f64 / self.1 as f64
    }
    pub fn align(self, a: u64, b: u64) -> (u64, u64) {
        self.shift_frames(a, b, 0).unwrap_or((a, b))
    }
    pub fn shift_frames(self, a: u64, b: u64, delta: i8) -> Option<(u64, u64)> {
        let (n, d) = (self.0 as u128, 1000 * self.1 as u128);
        let frame = |ms: u64| (ms as u128 * n + d / 2) / d;
        let ms = |f: u128| ((f * d + n / 2) / n) as u64;
        let start = frame(a);
        let end = frame(b).max(start + 1);
        let shifted = start.saturating_add_signed(delta as i128);
        let stop = ms(shifted + (end - start));
        (stop < 36_000_000_000).then(|| (ms(shifted), stop))
    }
}
#[test]
fn frame_grid() {
    for (rounded, exact) in [("23976/1000", "24000/1001"), ("2997/100", "30000/1001")] {
        for rate in [rounded, exact] {
            let fps = Fps::parse(rate).unwrap();
            assert_eq!(fps.align(36_036_000, 36_037_001), (36_036_000, 36_037_001));
        }
    }
    assert!(Fps::parse("0/0").is_none());
    assert_eq!(Fps::parse("25/1").unwrap().align(1019, 1020), (1000, 1040));
    assert_eq!(Fps::parse("25/1").unwrap().align(1001, 1002), (1000, 1040));
    let rate = Fps::parse("24000/1001").unwrap();
    assert_eq!(rate.align(1000, 2000), (1001, 2002));
    let (a, b) = rate.align(10800000, 10801234);
    assert_eq!(rate.align(a, b), (a, b));
}

#[test]
fn shift_whole_subtitle() {
    let fps = Fps::parse("25/1").unwrap();
    assert_eq!(fps.shift_frames(1000, 2000, 5), Some((1200, 2200)));
    assert_eq!(fps.shift_frames(80, 1080, -5), Some((0, 1000)));
    assert_eq!(fps.shift_frames(35_999_999_000, 35_999_999_960, 5), None);
    let fps = Fps::parse("24000/1001").unwrap();
    let (a, b) = fps.shift_frames(1000, 2000, 5).unwrap();
    assert_eq!((a, b), (1210, 2211));
    assert_eq!(fps.shift_frames(a, b, -5), Some((1001, 2002)));
}

// Round inward at a protected boundary, even when the gap is not a whole frame.
pub fn bounded_edge(target: u64, min: u64, max: u64, fps: Option<Fps>) -> Option<u64> {
    if min > max {
        return None;
    }
    let ms = target.clamp(min, max);
    let Some(rate) = fps else { return Some(ms) };
    let nearest = rate.align(ms, ms + 1).0;
    let delta = if nearest < min {
        1
    } else if nearest > max {
        -1
    } else {
        0
    };
    let adjusted = if delta == 0 {
        nearest
    } else {
        rate.shift_frames(ms, ms + 1, delta)?.0
    };
    (min..=max).contains(&adjusted).then_some(adjusted)
}

#[test]
fn gap_rounds_inward() {
    let fps = Fps::parse("25/1");
    assert_eq!(bounded_edge(1000, 1050, 2000, fps), Some(1080));
    assert_eq!(bounded_edge(2000, 1000, 1950, fps), Some(1920));
    assert_eq!(bounded_edge(1100, 1041, 1079, fps), None);
    assert_eq!(bounded_edge(1100, 1100, 1099, None), None);
    assert_eq!(bounded_edge(1000, 1050, 2000, None), Some(1050));
    let rate = Fps::parse("24000/1001");
    assert_eq!(bounded_edge(1000, 1002, 2000, rate), Some(1043));
}

pub fn insertion_span(
    previous_end: Option<u64>,
    next_start: Option<u64>,
    limit: u64,
    gap: u64,
    duration: u64,
    before: bool,
    fps: Option<Fps>,
) -> Option<(u64, u64)> {
    let left = previous_end.map_or(0, |t| t.saturating_add(gap));
    let right = next_start.map_or(limit, |t| t.saturating_sub(gap).min(limit));
    if before {
        let last = bounded_edge(right, left, right, fps)?;
        let start = bounded_edge(
            last.saturating_sub(duration),
            left,
            last.checked_sub(1)?,
            fps,
        )?;
        Some((start, last))
    } else {
        let first = bounded_edge(left, left, right, fps)?;
        let end = bounded_edge(
            first.saturating_add(duration),
            first.checked_add(1)?,
            right,
            fps,
        )?;
        Some((first, end))
    }
}

#[test]
fn insertion_reserves_both_gaps() {
    let fps = Fps::parse("25/1");
    assert_eq!(
        insertion_span(Some(1000), Some(2000), 5000, 50, 2000, false, fps),
        Some((1080, 1920))
    );
    assert_eq!(
        insertion_span(None, Some(3000), 5000, 50, 1000, true, fps),
        Some((1920, 2920))
    );
    assert_eq!(
        insertion_span(Some(1000), None, 35_999_999_999, 50, 2000, false, fps),
        Some((1080, 3080))
    );
    assert_eq!(
        insertion_span(Some(1000), Some(1100), 5000, 50, 2000, false, fps),
        None
    );
    assert_eq!(
        insertion_span(None, None, 5000, 50, 2000, false, None),
        Some((0, 2000))
    );
}
