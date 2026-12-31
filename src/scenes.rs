use super::{Editor, progress::SCENES};
use gpui_kit::Context;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
};
use vss_dark::audio::command;

#[derive(Default)]
pub struct Scenes {
    cuts: Option<Vec<u64>>,
    pub(super) hidden: bool,
    busy: bool,
    stage: Stage,
    pub report: String,
    cancel: Arc<AtomicBool>,
}
impl Drop for Scenes {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl Scenes {
    pub(super) fn plugin_data(&self) -> (&[u64], bool) {
        (
            self.cuts.as_deref().unwrap_or_default(),
            self.cuts.is_some() && !self.hidden,
        )
    }
    pub(super) fn has_results(&self) -> bool {
        self.cuts.is_some()
    }
    pub fn change(&mut self, path: &Path, time: u64, remove: bool) -> Result<(), String> {
        if self.busy {
            return Err("Shot change detection in progress".into());
        }
        let mut cuts = self.cuts.clone().unwrap_or_default();
        match (cuts.binary_search(&time), remove) {
            (Ok(i), true) => {
                cuts.remove(i);
            }
            (Err(i), false) => cuts.insert(i, time),
            _ => return Ok(()),
        }
        let p = cache(path).ok_or("No video file")?;
        super::preferences::write(&p, &serde_json::to_vec(&cuts).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        self.cuts = Some(cuts);
        self.hidden = false;
        Ok(())
    }
    pub fn backend(&self) -> &'static str {
        *self.stage.lock().unwrap()
    }
    pub fn label(&self) -> &'static str {
        if self.busy {
            "cancel_detection"
        } else if self.cuts.is_none() {
            "detect_scenes"
        } else if self.hidden {
            "show_scenes"
        } else {
            "hide_scenes"
        }
    }
    pub fn visible(&self, start: u64, span: u64) -> Vec<u64> {
        let Some(cuts) = self.cuts.as_ref().filter(|_| !self.hidden) else {
            return vec![];
        };
        cuts[cuts.partition_point(|&t| t < start)..cuts.partition_point(|&t| t < start + span)]
            .to_vec()
    }
    pub fn restore(&mut self, path: &Path) {
        self.cuts = cache(path).and_then(|p| {
            if fs::metadata(&p).ok()?.len() > 16 * 1024 * 1024 {
                return None;
            }
            let cuts: Vec<u64> = serde_json::from_slice(&fs::read(p).ok()?).ok()?;
            cuts.is_sorted().then_some(cuts)
        });
    }
}
fn cache(path: &Path) -> Option<PathBuf> {
    let meta = path.metadata().ok()?;
    let time = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let mut name = path.file_name()?.to_owned();
    name.push(format!(".vss-{}-{time}-v1.scenes", meta.len()));
    Some(path.with_file_name(name))
}
impl Editor {
    pub fn scene_action(&mut self, cx: &mut Context<Self>) {
        if self.media.is_none() {
            return;
        };
        if self.scenes.busy {
            self.scenes.cancel.store(true, Ordering::Relaxed);
            self.scenes.cancel = Default::default();
            self.scenes.busy = false;
            self.finish_job(SCENES, "scene_analysis_cancelled");
            return;
        }
        if self.scenes.cuts.is_some() {
            self.scenes.hidden = !self.scenes.hidden;
            return;
        }
        self.recalculate(Method::Cpu, cx);
    }
    pub fn recalculate(&mut self, method: Method, cx: &mut Context<Self>) {
        if self.scenes.busy {
            return;
        }
        let Some(path) = self.media.clone() else {
            return;
        };
        self.scenes.busy = true;
        self.scenes.stage = Arc::new(std::sync::Mutex::new(method.name()));
        let stage = self.scenes.stage.clone();
        let token = self.scenes.cancel.clone();
        let worker = token.clone();
        let ten_bit = self.streams.video_10bit;
        self.message.clear();
        let pos = self.begin(SCENES, cx);
        let task = cx.background_executor().spawn(async move {
            let mut report = String::new();
            let result = detect(&path, &worker, &pos, ten_bit, method, &stage, &mut report);
            let tmp = result.as_ref().ok().and_then(|cuts| {
                let p = cache(&path)?;
                let mut tmp = tempfile::NamedTempFile::new_in(p.parent()?).ok()?;
                serde_json::to_writer(&mut tmp, cuts).ok()?;
                tmp.flush().ok()?;
                Some((tmp, p))
            });
            (result, report, tmp)
        });
        cx.spawn(async move |weak, cx| {
            let (result, report, tmp) = task.await;
            let _ = weak.update(cx, |this, cx| {
                if !Arc::ptr_eq(&token, &this.scenes.cancel) {
                    return;
                }
                this.scenes.busy = false;
                this.scenes.report = report;
                match result {
                    Ok(cuts) => {
                        this.finish_job(
                            SCENES,
                            &format!(
                                "Shot changes detected: {} • {}",
                                cuts.len(),
                                this.scenes.backend()
                            ),
                        );
                        if !tmp.is_some_and(|(file, p)| file.persist(p).is_ok()) {
                            this.message.push_str(" • could not save .scenes");
                        }
                        this.scenes.hidden = this.prefs.js.hide_scenes;
                        this.scenes.cuts = Some(cuts);
                    }
                    Err(e) => {
                        let summary = super::status_line::scene_failure(method == Method::Vulkan, &e);
                        this.finish_job(SCENES, super::tr(summary));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
const N: usize = 64 * 36 * 3;
fn diff(a: &[u8], b: &[u8]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(&x, &y)| x.abs_diff(y) as u32)
        .sum::<u32>() as f32
        / N as f32
}
// Compare adjacent frames against the recent motion level. One frame of
// lookahead suppresses single-frame flashes that return to the same shot.
#[derive(Default)]
struct Detector {
    prior: Vec<u8>,
    last: Vec<u8>,
    motion: f32,
    candidate: Option<u64>,
    cuts: Vec<u64>,
}
impl Detector {
    fn push(&mut self, frame: &[u8], time: u64) {
        if !self.last.is_empty() {
            let delta = diff(&self.last, frame);
            let flash = if let Some(at) = self.candidate.take() {
                let flash = diff(&self.prior, frame) < delta * 0.42;
                if !flash {
                    self.cuts.push(at)
                }
                flash
            } else {
                false
            };
            // Sample brightness across the frame. Dark cuts can have very
            // little absolute contrast even when the entire shot changes.
            let level = |img: &[u8]| {
                img.iter().step_by(13).map(|&v| v as u32).sum::<u32>() as f32
                    / N.div_ceil(13) as f32
            };
            let gain = (level(frame).max(level(&self.last)) / 75.).clamp(0.40, 1.);
            if !flash && delta > 26. * gain && delta > self.motion * 2.7 + 12. * gain {
                self.candidate = Some(time);
            } else if !flash {
                self.motion = self.motion * 0.8 + delta * 0.2;
            }
        }
        std::mem::swap(&mut self.prior, &mut self.last);
        self.last.clear();
        self.last.extend_from_slice(frame);
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Method {
    #[default]
    Cpu,
    Vulkan,
}
impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Vulkan => "Vulkan Video",
        }
    }
}
type Stage = Arc<std::sync::Mutex<&'static str>>;
fn detect(
    path: &Path,
    cancel: &AtomicBool,
    progress: &AtomicU64,
    ten_bit: bool,
    method: Method,
    stage: &Stage,
    report: &mut String,
) -> Result<Vec<u64>, String> {
    let surface = if ten_bit { "p010le" } else { "nv12" };
    *stage.lock().unwrap() = method.name();
    let start = std::time::Instant::now();
    match scan(path, cancel, progress, surface, method) {
        Ok((cuts, frames)) => {
            report.push_str(&format!(
                "{} • {} frames • {:.1} fps • {} shot changes",
                method.name(),
                frames,
                frames as f64 / start.elapsed().as_secs_f64(),
                cuts.len()
            ));
            Ok(cuts)
        }
        Err(e) => {
            report.push_str(&format!("{} • {e}", method.name()));
            Err(report.clone())
        }
    }
}

fn diagnostic(line: &str, reason: &mut String) {
    let lower = line.to_ascii_lowercase();
    if reason.is_empty()
        && [
            "error",
            "failed",
            "not support",
            "no such filter",
            "not available",
            "cannot",
            "unknown",
            "invalid",
            "impossible",
            "not found",
            "no device",
            "no compute",
            "does not exist",
            "unrecognized",
        ]
        .iter()
        .any(|k| lower.contains(k))
    {
        *reason = line.trim().chars().take(350).collect();
    }
}
fn timestamp(s: &str) -> Option<u64> {
    if !s.contains("Parsed_showinfo") {
        return None;
    }
    s.split_once(" pts:")?
        .1
        .split_whitespace()
        .next()?
        .parse::<i64>()
        .ok()
        .map(|pts| pts.max(0) as u64)
}
fn scan(
    path: &Path,
    cancel: &AtomicBool,
    progress: &AtomicU64,
    fmt: &str,
    method: Method,
) -> std::io::Result<(Vec<u64>, usize)> {
    let mut cmd = command("ffmpeg");
    cmd.args(["-nostdin", "-nostats", "-hide_banner"]);
    let scale = "scale=64:36:flags=fast_bilinear";
    let chain = match method {
        Method::Vulkan => {
            cmd.args([
                "-xerror",
                "-hwaccel",
                "vulkan",
                "-hwaccel_output_format",
                "vulkan",
            ]);
            format!("scale_vulkan=64:36,hwdownload,format={fmt}")
        }
        Method::Cpu => {
            cmd.args(["-threads", "0", "-skip_loop_filter", "all"]);
            scale.to_string()
        }
    };
    let filter = format!("{chain},format=rgb24,settb=1/1000,showinfo=checksum=0");
    cmd.arg("-i").arg(path).args([
        "-map",
        "0:V:0",
        "-an",
        "-sn",
        "-dn",
        "-filter_threads",
        "1",
        "-vf",
        &filter,
        "-fps_mode",
        "passthrough",
    ]);

    cmd.args(["-f", "rawvideo", "pipe:1"]);
    let mut child = cmd.stderr(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let stderr = child.stderr.take().unwrap();
    let (send, recv) = std::sync::mpsc::channel();
    let reader = thread::spawn(move || {
        let mut reason = String::new();
        for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
            let s = String::from_utf8_lossy(&line);
            if let Some(t) = timestamp(&s) {
                let _ = send.send(t);
            } else if !s.contains("Parsed_showinfo") {
                diagnostic(&s, &mut reason)
            }
        }
        reason
    });
    let mut out = child.stdout.take().unwrap();
    let mut frame = [0u8; N];
    let mut d = Detector::default();
    let mut frames = 0;
    let mut complete = true;
    let mut last = std::time::Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) || last.elapsed().as_secs() > 30 {
            complete = false;
            break;
        }
        let t = match recv.recv_timeout(std::time::Duration::from_millis(150)) {
            Ok(pair) => pair,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => continue,
        };
        last = std::time::Instant::now();
        if out.read_exact(&mut frame).is_err() {
            complete = false;
            break;
        }
        d.push(&frame, t);
        frames += 1;
        progress.store(t, Ordering::Relaxed);
    }
    if !complete {
        let _ = child.kill();
    }
    drop(out);
    let status = child.wait()?;
    let reason = reader.join().unwrap_or_default();
    if !status.success() || !complete || frames == 0 {
        return Err(std::io::Error::other(if reason.is_empty() {
            format!("FFmpeg • missing frames or timestamps ({status})")
        } else {
            reason
        }));
    }
    if let Some(t) = d.candidate {
        d.cuts.push(t)
    }
    Ok((d.cuts, frames))
}
#[cfg(test)]
mod tests {
    #[test]
    fn diagnostics_and_time() {
        let mut reason = String::new();
        super::diagnostic(
            "[h264] Device does not support the VK_KHR_video_decode_queue extension!\r",
            &mut reason,
        );
        super::diagnostic("Error reinitializing filters!", &mut reason);
        assert!(reason.ends_with("VK_KHR_video_decode_queue extension!"));
        assert_eq!(
            super::timestamp("[Parsed_showinfo_1 @ 0x0] n: 1 pts:  10800009 pts_time:10800"),
            Some(10800009)
        );
        assert_eq!(
            super::timestamp("[Parsed_showinfo_1] n: 0 pts: -40 pts_time:-0.04"),
            Some(0)
        );
    }
    #[test]
    fn flash() {
        let mut d = super::Detector::default();
        for (i, v) in [5, 6, 255, 6, 7, 90, 90, 95].into_iter().enumerate() {
            d.push(&[v; super::N], i as u64);
        }
        assert_eq!(d.cuts, [5]);
        let mut night = super::Detector::default();
        for (i, v) in [5, 6, 5, 21, 22].into_iter().enumerate() {
            night.push(&[v; super::N], i as u64);
        }
        assert_eq!(night.cuts, [3]);
    }
    #[test]
    #[ignore = "requires ffmpeg"]
    fn movie() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scene.mkv");
        assert!(
            super::command("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=red:s=1280x720:r=50:d=4",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=blue:s=1280x720:r=50:d=4",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=green:s=1280x720:r=50:d=4",
                    "-filter_complex",
                    "[0:v][1:v][2:v]concat=n=3:v=1:a=0",
                    "-c:v",
                    "mpeg4"
                ])
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let start = std::time::Instant::now();
        let pos = super::AtomicU64::new(0);
        let mut report = String::new();
        let stage = super::Stage::default();
        let cuts = super::detect(
            &path,
            &super::AtomicBool::new(false),
            &pos,
            false,
            super::Method::Cpu,
            &stage,
            &mut report,
        )
        .unwrap();
        println!("{report}");
        assert!(report.contains("CPU") && report.contains("600 frames"));
        assert_eq!(pos.load(super::Ordering::Relaxed), 11980);
        println!("scene detection 12s: {:?}", start.elapsed());
        assert_eq!(cuts, [4000, 8000]);
    }
}
