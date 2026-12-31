use super::{speakers, speech_clip};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use vss_dark::audio::command;

fn components() -> Result<(Option<PathBuf>, Option<PathBuf>), String> {
    let app = std::env::current_exe().map_err(|e| e.to_string())?;
    let base = app.parent().unwrap();
    let home = crate::model_store::root().join("RoFormer");
    let dirs = [
        base.join("RoFormer"),
        base.to_owned(),
        home.clone(),
        home.join("v0.1.10"),
    ];
    let runtime = || {
        dirs.iter()
            .find(|dir| {
                [
                    "stems-split.exe",
                    "stems.dll",
                    "stems-ggml.dll",
                    "stems-ggml-vulkan.dll",
                ]
                .iter()
                .all(|f| dir.join(f).is_file())
            })
            .map(|dir| dir.join("stems-split.exe"))
    };
    let model = || {
        dirs.iter()
            .flat_map(|dir| [dir.join("models"), dir.clone()])
            .flat_map(|dir| fs::read_dir(dir).into_iter().flatten().flatten())
            .find_map(|item| {
                let name = item.file_name().to_string_lossy().to_ascii_lowercase();
                (name.starts_with("mel_band_roformer_kim")
                    && name.ends_with(".gguf")
                    && item.path().is_file())
                .then(|| item.path())
            })
    };
    Ok((runtime(), model()))
}
pub(super) fn missing_components() -> (bool, bool) {
    components()
        .map(|(runtime, model)| (model.is_none(), runtime.is_none()))
        .unwrap_or((true, true))
}

fn installation(
    download: bool,
    cancel: &AtomicBool,
    status: &Mutex<String>,
) -> Result<(PathBuf, PathBuf), String> {
    let io = |e: std::io::Error| e.to_string();
    let home = crate::model_store::root().join("RoFormer");
    let (runtime, model) = components()?;
    let missing = model.is_none();
    if download && (missing || runtime.is_none()) {
        *status.lock().unwrap() = "RoFormer • installing".into();
        let temp = crate::model_store::tempdir().map_err(io)?;
        let d = temp.path();
        let script = d.join("install_roformer.py");
        fs::write(&script, include_bytes!("../speakers/install_roformer.py")).map_err(io)?;
        fs::write(
            d.join("transcribe.py"),
            include_bytes!("../speakers/transcribe.py"),
        )
        .map_err(io)?;
        let python = super::setup::speech_python(status)?;
        let mut py = command(&python.to_string_lossy());
        py.arg("-I")
            .arg(script)
            .arg(&home)
            .arg(if missing { "model" } else { "runtime" });
        speakers::run(py, d, cancel, status)?;
        return installation(false, cancel, status);
    }
    Ok((
        runtime.ok_or("RoFormer • stems.cpp Vulkan is missing")?,
        model.ok_or("RoFormer • GGUF model is missing")?,
    ))
}

fn fingerprint(paths: &[&Path]) -> std::io::Result<DefaultHasher> {
    let mut hash = DefaultHasher::new();
    for p in paths {
        p.canonicalize()?.hash(&mut hash);
        let m = p.metadata()?;
        m.len().hash(&mut hash);
        m.modified()?.hash(&mut hash);
    }
    Ok(hash)
}
fn cache() -> PathBuf {
    crate::model_store::root().join("RoFormer/cache")
}
fn link(path: &Path, track: usize) -> Option<PathBuf> {
    let mut h = fingerprint(&[path]).ok()?;
    track.hash(&mut h);
    Some(cache().join(format!("{:016x}.track", h.finish())))
}
fn output_path(
    mut hash: DefaultHasher,
    track: usize,
    center: bool,
    span: Option<speech_clip::Clip>,
) -> PathBuf {
    (track, center, span).hash(&mut hash);
    cache().join(format!("{:016x}.flac", hash.finish()))
}
type Span = Option<speech_clip::Clip>;
type Record = (bool, Span, String);

fn covers(available: Span, requested: Span) -> bool {
    match (available, requested) {
        (None, _) => true,
        (Some((a, b)), Some((x, y))) => a <= x && y <= b,
        _ => false,
    }
}
fn records(index: &Path) -> Vec<Record> {
    fs::read(index.with_extension("ranges"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn cached_file(name: &str) -> Option<PathBuf> {
    let id = name.strip_suffix(".flac")?;
    if id.len() != 16 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let path = cache().join(name);
    fs::metadata(&path)
        .ok()
        .filter(|m| m.is_file() && m.len() > 0)
        .map(|_| path)
}
// A clip FLAC contains the original mix outside its processed interval.
pub fn available(path: &Path, track: usize, center: bool, clip: Span) -> Option<PathBuf> {
    let index = link(path, track)?;
    let records = records(&index);
    for &(fc, span, ref name) in records.iter().rev() {
        if fc == center
            && covers(span, clip)
            && let Some(file) = cached_file(name)
        {
            return Some(file);
        }
    }
    // Old .track pointers don't specify coverage. Verify the full/clip hash.
    let (exe, model) = installation(false, &AtomicBool::new(false), &Mutex::default()).ok()?;
    let hash = fingerprint(&[path, &model, &exe]).ok()?;
    for span in [None, clip] {
        let file = output_path(hash.clone(), track, center, span);
        if file.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) {
            remember_range(&index, &file, center, span);
            return Some(file);
        }
    }
    None
}
fn remember_range(index: &Path, file: &Path, center: bool, span: Span) {
    if let Some(name) = file.file_name().and_then(|n| n.to_str()) {
        let mut items = records(index);
        items.retain(|(_, _, n)| n != name && cached_file(n).is_some());
        items.push((center, span, name.to_owned()));
        if let Ok(bytes) = serde_json::to_vec(&items) {
            let _ = super::preferences::write(&index.with_extension("ranges"), &bytes);
        }
    }
}

#[cfg(test)]
mod coverage_tests {
    use super::covers;
    #[test]
    fn only_reuse_processed_audio() {
        assert!(covers(None, None));
        assert!(covers(None, Some((5, 20))));
        assert!(covers(Some((5, 20)), Some((5, 20))));
        assert!(covers(Some((5, 20)), Some((6, 12))));
        assert!(!covers(Some((5, 20)), None));
        assert!(!covers(Some((5, 20)), Some((4, 10))));
        assert!(!covers(Some((5, 20)), Some((15, 21))));
    }
}
pub fn restore(path: &Path, track: usize) -> Option<PathBuf> {
    let index = link(path, track)?;
    if let Ok(name) = fs::read_to_string(&index)
        && name
            .strip_suffix(".flac")
            .is_some_and(|id| id.len() == 16 && id.bytes().all(|c| c.is_ascii_hexdigit()))
        && cache().join(&name).is_file()
    {
        return Some(cache().join(name));
    }
    // Older installations stored only the content-keyed FLAC.
    let (exe, model) = installation(false, &AtomicBool::new(false), &Mutex::default()).ok()?;
    let hash = fingerprint(&[path, &model, &exe]).ok()?;
    let file = [false, true]
        .map(|center| output_path(hash.clone(), track, center, None))
        .into_iter()
        .find(|f| f.is_file())?;
    remember(&index, &file);
    Some(file)
}
fn remember(index: &Path, file: &Path) {
    if let Some(name) = file.file_name().and_then(|n| n.to_str()) {
        let _ = super::preferences::write(index, name.as_bytes());
    }
}
pub fn separate(
    path: &Path,
    track: usize,
    center: bool,
    clip: Option<speech_clip::Clip>,
    cancel: &AtomicBool,
    status: &Mutex<String>,
) -> Result<PathBuf, String> {
    let index = link(path, track);
    if let Some(file) = available(path, track, center, clip) {
        if let Some(index) = index {
            remember(&index, &file);
        }
        return Ok(file);
    }
    if !cfg!(windows) {
        return Err("RoFormer · stems.cpp · Windows x64".into());
    }
    let file = render(path, track, center, clip, cancel, status)?;
    if let Some(index) = index {
        remember(&index, &file);
        remember_range(&index, &file, center, clip);
    }
    Ok(file)
}
fn render(
    path: &Path,
    track: usize,
    center: bool,
    clip: Option<speech_clip::Clip>,
    cancel: &AtomicBool,
    status: &Mutex<String>,
) -> Result<PathBuf, String> {
    let (exe, model) = installation(true, cancel, status)?;
    let io = |e: std::io::Error| e.to_string();
    let hash = fingerprint(&[path, &model, &exe]).map_err(io)?;
    let cache = cache();
    fs::create_dir_all(&cache).map_err(io)?;
    let cached = |span| output_path(hash.clone(), track, center, span);
    if clip.is_some()
        && cached(None)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    {
        return Ok(cached(None));
    }
    let output = cached(clip);
    if output.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) {
        return Ok(output);
    }
    let temp = tempfile::tempdir_in(cache).map_err(io)?;
    let d = temp.path();
    let set = |s: String| *status.lock().unwrap() = s;
    set("RoFormer • FFmpeg".into());
    let mut ff = command("ffmpeg");
    speech_clip::input(&mut ff, path, clip);
    ff.args(["-map", &format!("0:a:{track}"), "-vn", "-sn"]);
    if center {
        ff.args(["-af", "pan=stereo|c0=FC|c1=FC"]);
    }
    // Bound stems.cpp memory even for feature-length sources.
    ff.args([
        "-ac",
        "2",
        "-ar",
        "44100",
        "-c:a",
        "pcm_s16le",
        "-f",
        "segment",
        "-segment_time",
        "120",
    ])
    .arg(d.join("%06d.wav"));
    speakers::run(ff, d, cancel, status)?;
    let count = fs::read_dir(d).map_err(io)?.count();
    if count == 0 {
        return Err("RoFormer • no audio".into());
    }
    let durations: Vec<_> = (0..count)
        .map(|i| {
            let wav =
                hound::WavReader::open(d.join(format!("{i:06}.wav"))).map_err(|e| e.to_string())?;
            Ok::<_, String>(wav.duration() as f64 / 44100.)
        })
        .collect::<Result<_, _>>()?;
    let total = durations.iter().sum::<f64>();
    let mut finish = rate().map(|r| r * total);
    let clock = std::time::Instant::now();
    let mut completed = 0.;
    let mut measured = 0.;
    let mut list = String::new();
    for i in 0..count {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let input = format!("{i:06}.wav");
        let label = format!("RoFormer • {}/{}", i + 1, count);
        set(label.clone());
        let log = d.join("progress");
        let mut cmd = command(&exe.to_string_lossy());
        cmd.current_dir(d).arg("-m").arg(&model).args([
            "-i",
            &input,
            "-o",
            ".",
            "--device",
            "gpu",
            "--overlap",
            "0",
            "--stems",
            "vocals",
        ]);
        let mut child = cmd
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log).map_err(io)?)
            .spawn()
            .map_err(io)?;
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("cancelled".into());
            }
            let bytes = fs::read(&log).unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes);
            if let Some(code) = child.try_wait().map_err(io)? {
                if !code.success() {
                    return Err(format!(
                        "{label} • {code} {}",
                        text.lines()
                            .last()
                            .unwrap_or("")
                            .chars()
                            .take(180)
                            .collect::<String>()
                    ));
                }
                break;
            }
            if let Some((_, tail)) = text.rsplit_once("segment ") {
                let part = tail.split_whitespace().next().unwrap_or("");
                let elapsed = clock.elapsed().as_secs_f64();
                let done = completed + durations[i] * fraction(part);
                if done > measured {
                    measured = done;
                    finish = Some(elapsed * total / done);
                }
                let eta = finish
                    .map(|t| {
                        format!(
                            " • ~{}",
                            estimate(1., ((t - elapsed).max(1.) * 1000.) as u64)
                        )
                    })
                    .unwrap_or_default();
                set(format!("{label}{eta} • {part}"))
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        completed += durations[i];
        fs::remove_file(d.join(&input)).map_err(io)?;
        fs::rename(d.join("vocals.wav"), d.join(&input)).map_err(io)?;
        list.push_str(&format!("file '{input}'\n"));
    }
    let elapsed = clock.elapsed().as_secs_f64();
    fs::write(d.join("parts.txt"), list).map_err(io)?;
    set("RoFormer • FLAC".into());
    let mut ff = command("ffmpeg");
    ff.args(["-nostdin", "-v", "error", "-xerror", "-f", "concat", "-i"])
        .arg(d.join("parts.txt"));
    if let Some((a, b)) = clip {
        // Preserve the original sound outside the selection on the movie timeline.
        ff.arg("-i").arg(path);
        let start = a * 441 / 10;
        let end = b * 441 / 10;
        let filter = format!(
            "[1:a:{track}]aresample=44100,aformat=channel_layouts=stereo,asplit=2[x][y];[x]atrim=end_sample={start},asetpts=N/SR/TB[p];[0:a]apad,atrim=end_sample={},asetpts=N/SR/TB[q];[y]atrim=start_sample={end},asetpts=N/SR/TB[r];[p][q][r]concat=n=3:v=0:a=1[out]",
            end - start
        );
        ff.args(["-filter_complex", &filter, "-map", "[out]"]);
    }
    let tmp = d.join("audio.flac");
    ff.args(["-c:a", "flac", "-compression_level", "2"])
        .arg(&tmp);
    speakers::run(ff, d, cancel, status)?;
    fs::rename(tmp, &output).map_err(io)?;
    if total > 0. {
        let _ = super::preferences::write(
            &crate::model_store::root().join("RoFormer/rate.txt"),
            (elapsed / total).to_string().as_bytes(),
        );
    }
    Ok(output)
}

pub fn rate() -> Option<f64> {
    fs::read_to_string(crate::model_store::root().join("RoFormer/rate.txt"))
        .ok()?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|r| r.is_finite() && *r > 0.)
}

fn fraction(part: &str) -> f64 {
    match part
        .split_once('/')
        .and_then(|(n, m)| Some((n.parse::<u32>().ok()?, m.parse::<u32>().ok()?)))
    {
        Some((n, m)) if n > 0 && n <= m => (n - 1) as f64 / m as f64,
        _ => 0.,
    }
}

pub fn estimate(rate: f64, ms: u64) -> String {
    let t = (rate * ms as f64 / 1000.).ceil() as u64;
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}

#[test]
fn separation_estimates() {
    assert_eq!(estimate(1.25, 3600000), "01:15:00");
    assert_eq!(estimate(0.5, 1500), "00:00:01");
    assert_eq!(fraction("3/4"), 0.5);
    for part in ["1/5", "2/0", "abc"] {
        assert_eq!(fraction(part), 0.);
    }
}
