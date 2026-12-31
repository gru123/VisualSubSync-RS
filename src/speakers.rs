use super::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use std::{
    collections::BTreeMap,
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use vss_dark::audio::command;
type Turn = (u64, u64, String);
type Vectors = BTreeMap<String, Vec<f32>>;
pub(super) type Output = (Vec<Turn>, Vectors, String);
type Bank = BTreeMap<String, Vec<Vec<f32>>>;
type Cancel = Arc<AtomicBool>;
const SLOT: usize = 2;
pub use super::runtime_paths::home;
pub fn python() -> PathBuf {
    if let Some(p) = std::env::var_os("VSS_PYTHON") {
        return p.into();
    }
    let managed = model_store::root().join("diary-env");
    if managed.join(".ready").is_file() && runtime_paths::interpreter(&managed).is_file() {
        return runtime_paths::interpreter(&managed);
    }
    let installed = runtime_paths::interpreter(&home().join("env"));
    if installed.exists() {
        installed
    } else {
        if cfg!(windows) { "python" } else { "python3" }.into()
    }
}
fn cache(path: &Path, track: usize, ch: Channels, preview: bool, count: usize) -> Option<PathBuf> {
    let meta = path.metadata().ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let mut name = path.file_name()?.to_owned();
    name.push(format!(
        ".vss-{}-{modified}-{track}-{ch:?}-{preview}-{count}-v1.speakers",
        meta.len()
    ));
    Some(path.with_file_name(name))
}
fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(bytes)?;
    tmp.flush()?;
    tmp.persist(path)?;
    Ok(())
}
fn bank() -> Result<Bank, String> {
    let p = home().join("profiles.json");
    if !p.exists() {
        return Ok(Bank::new());
    }
    serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
fn recognize(v: &[f32], db: &Bank) -> Option<(String, f32)> {
    let mut scores = vec![];
    for (name, vs) in db {
        let mut sum = vec![0f32; v.len()];
        for sample in vs.iter().filter(|x| x.len() == v.len()) {
            for (a, b) in sum.iter_mut().zip(sample) {
                *a += b
            }
        }
        let norm = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0. {
            scores.push((
                name.clone(),
                sum.iter().zip(v).map(|(a, b)| a * b).sum::<f32>() / norm,
            ))
        }
    }
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    let best = scores.first()?;
    (best.1 >= 0.76 && best.1 - scores.get(1).map_or(-1., |x| x.1) >= 0.10).then(|| best.clone())
}
pub(super) fn run(
    mut cmd: Command,
    dir: &Path,
    cancel: &AtomicBool,
    status: &std::sync::Mutex<String>,
) -> Result<(), String> {
    model_store::configure(&mut cmd);
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| {
            format!(
                "Could not start {} • check the installation",
                cmd.get_program().to_string_lossy()
            )
        })?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("cancelled".into());
        }
        if let Ok(s) = fs::read_to_string(dir.join("status"))
            && !s.is_empty()
        {
            *status.lock().unwrap() = s
        }
        if let Some(code) = child.try_wait().map_err(|e| e.to_string())? {
            return if code.success() {
                Ok(())
            } else {
                Err(format!("{} • error ({code})", status.lock().unwrap()))
            };
        }
        std::thread::sleep(std::time::Duration::from_millis(180));
    }
}
struct Task {
    path: PathBuf,
    track: usize,
    ch: Channels,
    preview: bool,
    count: usize,
    mode: usize,
    cancel: Cancel,
    status: Arc<std::sync::Mutex<String>>,
}
impl Task {
    fn execute(&self, restore: bool) -> Result<(Output, Option<PathBuf>), String> {
        self.execute_range(restore, None)
    }
    fn execute_range(
        &self,
        restore: bool,
        clip: Option<speech_clip::Clip>,
    ) -> Result<(Output, Option<PathBuf>), String> {
        let file = if clip.is_some() {
            None
        } else {
            cache(&self.path, self.track, self.ch, self.preview, self.count)
        };
        let bytes = if restore {
            let p = file.as_ref().ok_or("Missing file")?;
            if p.metadata()
                .map_err(|_| "no_results_for_this_mode_track_and_speaker")?
                .len()
                > 64 * 1024 * 1024
            {
                return Err("the_speakers_file_is_too_large".into());
            }
            fs::read(p).map_err(|e| e.to_string())?
        } else {
            let python = setup::diary_python(&self.status)?;
            if self.cancel.load(Ordering::Relaxed) {
                return Err("cancelled".into());
            }
            *self.status.lock().unwrap() = "diarization_ffmpeg".into();
            let tmp = crate::model_store::tempdir().map_err(|e| e.to_string())?;
            let dir = tmp.path();
            let mut ff = command("ffmpeg");
            speech_clip::input(&mut ff, &self.path, clip);
            ff.args(["-map", &format!("0:a:{}", self.track), "-vn", "-sn"]);
            if self.preview {
                ff.args(["-t", "300"]);
            }
            if self.ch == Channels::Center {
                ff.args(["-af", "pan=mono|c0=FC"]);
            }
            ff.args(["-ac", "1", "-ar", "16000", "-f", "s16le"])
                .arg(dir.join("audio.pcm"));
            run(ff, dir, &self.cancel, &self.status)?;
            fs::create_dir_all(home())
                .and_then(|_| {
                    fs::write(dir.join("worker.py"), include_str!("../speakers/worker.py"))
                })
                .and_then(|_| {
                    fs::write(
                        dir.join("accelerator.py"),
                        include_str!("../speakers/accelerator.py"),
                    )
                })
                .map_err(|e| e.to_string())?;
            *self.status.lock().unwrap() = "diarization_starting_python".into();
            let mut py = Command::new(python);
            {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    py.creation_flags(0x08000000);
                }
            }
            py.arg("-I")
                .arg(dir.join("worker.py"))
                .arg(if cfg!(windows) {
                    ["auto", "cpu", "dml"][self.mode]
                } else {
                    "cpu"
                })
                .arg(self.count.to_string())
                .arg(model_store::root());
            run(py, dir, &self.cancel, &self.status)?;
            fs::read(dir.join("result")).map_err(|e| e.to_string())?
        };
        let out: Output = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if out.0.is_empty() {
            return Err("no_speech_detected".into());
        }
        if out.0.iter().any(|(a, b, id)| {
            b <= a
                || *b > 864000000
                || !id.starts_with("SPEAKER_")
                || id.contains([',', '\n', '\r'])
        }) || !out.0.is_sorted_by_key(|t| t.0)
        {
            return Err("invalid_speaker_data".into());
        }
        Ok((out, if restore { None } else { file }))
    }
}
#[derive(Default)]
pub struct Voices {
    session: u64,
    pub open: bool,
    cancel: Cancel,
    status: Arc<std::sync::Mutex<String>>,
    data: Output,
    names: BTreeMap<String, String>,
    scores: BTreeMap<String, f32>,
    selected: usize,
    spans: Vec<(u64, u64)>,
    preview: bool,
    full_range: bool,
    mode: usize,
    policy: usize,
    count: usize,
    profiles: Vec<String>,
    delete: Option<String>,
    review: Vec<(u64, u64)>,
}
impl Drop for Voices {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
}
fn color(id: &str) -> u32 {
    let i = id
        .trim_start_matches("SPEAKER_")
        .parse::<usize>()
        .unwrap_or(0);
    [
        0x51baff, 0xf5c96b, 0xcb99ff, 0x39e8b3, 0xfc8b98, 0xe29d68, 0x88afee, 0xc4e975,
    ][i % 8]
}
impl Voices {
    #[cfg(test)]
    pub fn fake_voice(&mut self) {
        self.names.insert("SPEAKER_00".into(), "SPEAKER_00".into());
        self.data.0.push((1000, 2040, "SPEAKER_00".into()));
        self.index_voice();
    }
    pub(super) fn plugin_turns(&self) -> Vec<(u64, u64, &str, &str)> {
        self.data
            .0
            .iter()
            .map(|(a, b, id)| {
                (
                    *a,
                    *b,
                    id.as_str(),
                    self.names.get(id).map_or("", String::as_str),
                )
            })
            .collect()
    }
    pub fn bars(&self, base: u64, len: u64) -> Vec<(u64, u64, u32)> {
        self.data
            .0
            .iter()
            .take_while(|t| t.0 < base + len)
            .filter(|t| t.1 > base)
            .map(|(a, b, id)| ((*a).max(base), (*b).min(base + len), color(id)))
            .collect()
    }
    pub fn highlight(&self, a: u64, b: u64) -> Option<u32> {
        if !self.open {
            return None;
        }
        let id = self.names.keys().nth(self.selected)?;
        let i = self.spans.partition_point(|t| t.1 <= a);
        self.spans.get(i).filter(|t| t.0 < b).map(|_| color(id))
    }
    fn index_voice(&mut self) {
        self.spans.clear();
        let Some(id) = self.names.keys().nth(self.selected) else {
            return;
        };
        for &(a, b, _) in self.data.0.iter().filter(|t| &t.2 == id) {
            if let Some(last) = self.spans.last_mut()
                && a <= last.1
            {
                last.1 = last.1.max(b)
            } else {
                self.spans.push((a, b))
            }
        }
    }
    pub fn uncertain(&self, a: u64, b: u64) -> bool {
        self.review.binary_search(&(a, b)).is_ok()
    }
    fn item(&self) -> Option<(String, u64, u64, u64)> {
        let id = self.names.keys().nth(self.selected)?;
        let mut best = (0, 0);
        let mut total = 0;
        for (a, b, _) in self.data.0.iter().filter(|t| &t.2 == id) {
            total += b - a;
            if b - a > best.1 - best.0 {
                best = (*a, *b)
            }
        }
        Some((id.clone(), best.0, best.1.min(best.0 + 8000), total))
    }
    fn suggestions(&mut self, db: &Bank) {
        for (id, v) in &self.data.1 {
            let time: u64 = self
                .data
                .0
                .iter()
                .filter(|t| &t.2 == id)
                .map(|t| t.1 - t.0)
                .sum();
            if time >= 8000
                && let Some((name, score)) = recognize(v, db)
                && self.names.get(id) == Some(id)
            {
                self.names.insert(id.clone(), name);
                self.scores.insert(id.clone(), score);
            }
        }
    }
    pub(super) fn covers_range(&self, clip: Option<speech_clip::Clip>) -> bool {
        !self.data.0.is_empty()
            && (!self.preview || clip.is_some_and(|(_, b)| b <= 300000))
            && clip.is_none_or(|(a, b)| self.data.0.iter().any(|(x, y, _)| *x < b && *y > a))
    }
    pub(super) fn clip(&self, (start, end): speech_clip::Clip) -> Option<Output> {
        let turns = self
            .data
            .0
            .iter()
            .filter(|(a, b, _)| *a < end && *b > start)
            .map(|(a, b, id)| {
                (
                    a.saturating_sub(start),
                    (*b).min(end) - start,
                    self.names.get(id).unwrap_or(id).clone(),
                )
            })
            .collect::<Vec<_>>();
        (!turns.is_empty()).then(|| (turns, Default::default(), String::new()))
    }
    pub(super) fn assign_clip(&self, out: &Output, start: u64, rows: &mut [Cue]) {
        let mut local = Self::default();
        local.policy = self.policy;
        local.data.0 = out
            .0
            .iter()
            .map(|(a, b, id)| (a + start, b + start, id.clone()))
            .collect();
        local.names = out.0.iter().map(|t| (t.2.clone(), t.2.clone())).collect();
        local.assign(rows);
    }
    fn update_names(&self, rows: &mut [Cue]) -> usize {
        let mut count = 0;
        for e in rows.iter_mut().filter_map(|row| row.3.as_mut()) {
            if let Some((session, id, previous)) = &mut e.voice
                && *session == self.session
                && *previous == e.actor
                && let Some(name) = self.names.get(id)
                && name != previous
            {
                e.actor = name.clone();
                *previous = name.clone();
                count += 1;
            }
        }
        count
    }
    fn empty_cues(&self, fps: Option<media::Fps>, doc: Option<&Ass>) -> Vec<Cue> {
        self.data
            .0
            .iter()
            .filter(|(a, b, _)| b > a)
            .map(|(a, b, id)| {
                let (a, b) = fps.map_or((*a, *b), |f| f.align(*a, *b));
                let mut cue = Cue(a, b, String::new(), doc.map(Ass::blank_event));
                let e = cue.ensure_actor();
                e.actor = self.names.get(id).unwrap_or(id).clone();
                e.voice = Some((self.session, id.clone(), e.actor.clone()));
                cue
            })
            .collect()
    }
    pub(super) fn assign(&mut self, rows: &mut [Cue]) -> usize {
        self.review.clear();
        let mut n = 0;
        let mut candidates = vec![];
        for Cue(a, b, _, _) in rows.iter() {
            let mut times = BTreeMap::<&str, u64>::new();
            for (start, end, id) in self
                .data
                .0
                .iter()
                .take_while(|t| t.0 < *b)
                .filter(|t| t.1 > *a)
            {
                *times.entry(id).or_default() += end.min(b) - start.max(a);
            }
            let total: u64 = times.values().sum();
            let (who, d) = times.into_iter().max_by_key(|x| x.1).unwrap_or_default();
            let cover = d as f64 / (b - a).max(1) as f64;
            let share = d as f64 / total.max(1) as f64;
            candidates.push((
                who,
                d,
                share,
                cover,
                d >= 240 && cover >= 0.35 && share >= 0.72 && total - d < 450,
            ));
        }
        for i in 0..rows.len() {
            let (who, d, share, cover, strong) = candidates[i];
            let (a, b) = (rows[i].0, rows[i].1);
            if self.preview && b > 300000 {
                continue;
            }
            let context = i > 0
                && i + 1 < rows.len()
                && a.checked_sub(rows[i - 1].1).is_some_and(|x| x <= 2000)
                && rows[i + 1].0.checked_sub(b).is_some_and(|x| x <= 2000)
                && candidates[i - 1].4
                && candidates[i + 1].4
                && candidates[i - 1].0 == candidates[i + 1].0;
            let same = context && candidates[i - 1].0 == who;
            let balanced = (!context || same)
                && ((share >= 0.78 && cover >= 0.35 && d >= 450)
                    || (share >= 0.98 && cover >= 0.25 && d >= 350)
                    || (same
                        && ((share >= 0.72 && cover >= 0.35 && d >= 400)
                            || (share >= 0.98 && cover >= 0.15 && d >= 200))));
            let Some(event) = rows[i].3.as_mut() else {
                continue;
            };
            if !event.actor.trim().is_empty() {
                continue;
            }
            if !strong {
                self.review.push((a, b))
            }
            if d > 0 && (strong || self.policy == 2 || (self.policy == 0 && balanced)) {
                event.actor = self.names[who].clone();
                event.voice = Some((self.session, who.to_owned(), event.actor.clone()));
                n += 1;
            }
        }
        self.review.sort_unstable();
        n
    }
}
#[derive(Copy, Clone)]
enum Op {
    Commit,
    Toggle,
    Preview,
    Full,
    Restore(bool),
    Cancel,

    Pick(usize),
    Next(bool),
    Jump(bool),
    Listen,
    Remember,
    Forget,
    ApplyNames,
    Convert,
    Match,
}
impl Editor {
    fn set_speakers(&mut self, out: Output, preview: bool, w: &mut Window, cx: &mut Context<Self>) {
        let v = &mut self.voices;
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        v.session = NEXT.fetch_add(1, Ordering::Relaxed);
        v.preview = preview;
        v.full_range = !preview;
        v.selected = 0;
        v.review.clear();
        v.scores.clear();
        v.names = out.0.iter().map(|t| (t.2.clone(), t.2.clone())).collect();
        v.data = out;
        v.index_voice();
        if let Ok(db) = bank() {
            v.profiles = db.keys().cloned().collect();
            v.suggestions(&db)
        }
        self.voice_field(w, cx);
    }
    pub(super) fn accept_speakers(
        &mut self,
        out: Output,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        self.set_speakers(out, false, w, cx);
        self.voices.open = true;
        self.prefs.panel = false;
        self.voices.assign(&mut self.rows)
    }
    pub(super) fn speech_diary(
        &self,
        track: usize,
        ch: Channels,
        clip: Option<speech_clip::Clip>,
        reuse: bool,
        cancel: Cancel,
        status: Arc<std::sync::Mutex<String>>,
    ) -> impl FnOnce(Option<PathBuf>) -> Result<Output, String> + Send + use<> {
        let existing = if reuse {
            match clip {
                Some(span) => self.voices.clip(span),
                None if !self.voices.preview && !self.voices.data.0.is_empty() => {
                    Some(self.voices.data.clone())
                }
                _ => None,
            }
        } else {
            None
        };
        let mut task = Task {
            path: self.media.clone().or_else(|| self.audio.clone()).unwrap(),
            track,
            ch,
            preview: false,
            count: if clip.is_some() { 0 } else { self.voices.count },
            mode: self.voices.mode,
            cancel,
            status,
        };
        move |clean: Option<PathBuf>| {
            if let Some(out) = existing {
                return Ok(out);
            }
            if let Some(file) = clean {
                task.path = file;
                task.track = 0;
                task.ch = Channels::All;
            }
            let (mut out, file) = task.execute_range(false, clip)?;
            if let Some((start, _)) = clip {
                // Cluster numbers from a short run are unrelated to those for the entire film.
                let names = bank().unwrap_or_default();
                let labels = out
                    .1
                    .iter()
                    .filter_map(|(id, v)| recognize(v, &names).map(|(name, _)| (id.clone(), name)))
                    .collect::<BTreeMap<_, _>>();
                for (_, _, id) in &mut out.0 {
                    *id = labels
                        .get(id)
                        .cloned()
                        .filter(|s| !s.contains([',', '\r', '\n']))
                        .unwrap_or_else(|| format!("{id}@{start}"));
                }
            }

            if let Some(path) = file
                && let Ok(data) = serde_json::to_vec(&out)
            {
                let _ = save(&path, &data);
            }
            Ok(out)
        }
    }
    pub fn reset_voices(&mut self) {
        let open = self.voices.open;
        let options = (
            self.voices.full_range,
            self.voices.mode,
            self.voices.policy,
            self.voices.count,
        );
        self.voices = Default::default();
        self.voices.open = open;
        (
            self.voices.full_range,
            self.voices.mode,
            self.voices.policy,
            self.voices.count,
        ) = options;
        self.jobs[SLOT] = None;
    }
    fn voice_field(&self, w: &mut Window, cx: &mut Context<Self>) {
        let value = self
            .voices
            .names
            .values()
            .nth(self.voices.selected)
            .cloned()
            .unwrap_or_default();
        self.voice_name
            .update(cx, |field, cx| field.set_value(value, w, cx));
    }
    pub(super) fn commit_voice_name(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.voice_op(Op::Commit, w, cx) {
            self.message = e;
        }
        cx.notify();
    }
    fn refresh_voice_names(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut rows = self.rows.clone();
        if self.voices.update_names(&mut rows) > 0 {
            self.checkpoint();
            self.rows = rows;
            self.load(w, cx);
        }
    }
    fn after_analysis(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.voices.data.0.is_empty() {
            return;
        }
        let empty = self.rows.is_empty();
        if !empty {
            self.message = self.voice_op(Op::ApplyNames, w, cx).unwrap_or_else(|e| e);
            return;
        }
        if empty && self.nav.mode.locked() {
            self.message = tr("subtitle_times_are_locked").into();
            return;
        }
        let view = cx.entity().downgrade();
        let session = self.voices.session;
        w.open_alert_dialog(cx, move |a, _, cx| {
            let v = view.clone();
            let stt = view.clone();
            let footer = bar()
                .justify_center()
                .child(
                    ui_button("transcribe-voices", cx)
                        .label(tr("transcribe"))
                        .on_click(move |_, w, cx| {
                            w.close_dialog(cx);
                            let _ = stt.update(cx, |this, cx| {
                                if this.voices.session == session && this.rows.is_empty() {
                                    this.transcribe_voices(this.voices.preview, w, cx);
                                }
                            });
                        }),
                )
                .child(commands::footer(tr("without_text"), Some(tr("cancel")), cx));
            a.centered()
                .confirm()
                .title(commands::centered(tr("speaker_diarization")))
                .description(commands::centered(tr(
                    "create_actor_cues_without_text_or_transcribe_the",
                )))
                .footer(footer)
                .on_ok(move |_, w, cx| {
                    let _ = v.update(cx, |this, cx| {
                        if this.voices.session != session || this.rows.is_empty() != empty {
                            return;
                        }
                        let rows = this.voices.empty_cues(this.streams.fps, this.ass.as_ref());
                        if !rows.is_empty() {
                            this.checkpoint();
                            this.rows = rows;
                            this.index = 0;
                            this.loaded = true;
                            this.selection = Default::default();
                            this.load(w, cx);
                        }
                        cx.notify();
                    });
                    true
                })
        });
    }
    pub(super) fn start_analysis(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.message = self
            .voice_op(
                if self.voices.full_range {
                    Op::Full
                } else {
                    Op::Preview
                },
                w,
                cx,
            )
            .unwrap_or_else(|e| e);
        cx.notify();
    }
    fn voice_op(
        &mut self,
        op: Op,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        use Op::*;
        if matches!(op, Preview | Full)
            && !model_store::ensure(w, cx, move |this, w, cx| {
                this.message = this.voice_op(op, w, cx).unwrap_or_else(|e| e);
            })
        {
            return Ok(String::new());
        }
        if !matches!(op, Cancel)
            && let Some((id, ..)) = self.voices.item()
        {
            let value = self.voice_name.read(cx).value().trim().to_owned();
            if value.contains([',', '\n', '\r']) {
                return Err(tr("actor_names_cannot_contain_commas").into());
            }
            if self.voices.names[&id] != value {
                if self.draft(cx)? != *self.current() {
                    return Err("Apply the current subtitle edit first".into());
                }
                self.voices.scores.remove(&id);
                self.voices
                    .names
                    .insert(id.clone(), if value.is_empty() { id } else { value });
                self.refresh_voice_names(w, cx);
                self.voice_field(w, cx);
            }
        }
        if !matches!(op, Forget) {
            self.voices.delete = None;
        }
        match op {
            Commit => {}
            Toggle => {
                self.voices.open = !self.voices.open;
                if self.voices.open && !self.prefs.help_seen {
                    self.open_setup();
                }
            }

            Pick(i) => {
                if i >= self.voices.names.len() {
                    return Err(tr("no_voice_selected").into());
                }
                self.voices.selected = i;
                self.voices.index_voice();
                self.voice_field(w, cx);
                return self.voice_op(Listen, w, cx);
            }
            Cancel => {
                self.voices.cancel.store(true, Ordering::Relaxed);
                self.voices.cancel = Default::default();
                self.finish_job(SLOT, tr("analysis_cancelled"));
                return Ok(self.message.clone());
            }
            Preview | Full | Restore(_) => {
                if self.loading || self.prefs.installing || self.jobs[SLOT].is_some() {
                    return Err("Wait for analysis to finish".into());
                }
                let preview = matches!(op, Preview | Restore(true));
                let path = self
                    .audio
                    .clone()
                    .ok_or(tr("open_media_and_select_an_audio_track"))?;
                let cancel = Arc::new(AtomicBool::new(false));
                self.voices.cancel = cancel.clone();
                self.voices.status = Arc::new(std::sync::Mutex::new("FFmpeg".into()));
                let job = Task {
                    path,
                    track: self.audio_index(),
                    ch: self.channels,
                    preview,
                    count: self.voices.count,
                    mode: self.voices.mode,
                    cancel: cancel.clone(),
                    status: self.voices.status.clone(),
                };
                self.begin(SLOT, cx);
                let task = cx
                    .background_executor()
                    .spawn(async move { job.execute(matches!(op, Restore(_))) });
                cx.spawn_in(w, async move |weak, cx| {
                    let result = task.await;
                    let _ = cx.update(|w, cx| {
                        weak.update(cx, |this, cx| {
                            if !Arc::ptr_eq(&cancel, &this.voices.cancel) {
                                return;
                            }
                            match result {
                                Err(e) => this.finish_job(SLOT, i18n::translate(&e)),
                                Ok((out, file)) => {
                                    let mut msg = format!(
                                        "{} · {} • {}",
                                        tr("speakers_2"),
                                        out.0
                                            .iter()
                                            .map(|t| &t.2)
                                            .collect::<std::collections::BTreeSet<_>>()
                                            .len(),
                                        out.2
                                    );
                                    if let Some(p) = file
                                        && !serde_json::to_vec(&out)
                                            .is_ok_and(|bytes| save(&p, &bytes).is_ok())
                                    {
                                        msg.push_str(" • could not save .speakers")
                                    }
                                    this.set_speakers(out, preview, w, cx);
                                    this.finish_job(SLOT, &msg);
                                    this.after_analysis(w, cx);
                                }
                            }
                            cx.notify();
                        })
                    });
                })
                .detach();
            }
            Jump(forward) => {
                let len = self.rows.len();
                let next = (1..=len)
                    .map(|step| (self.index + if forward { step } else { len - step }) % len)
                    .find(|&i| {
                        self.voices
                            .highlight(self.rows[i].0, self.rows[i].1)
                            .is_some()
                    })
                    .ok_or(tr("no_subtitles_for_this_voice"))?;
                self.act(Select(next), None, w, cx)?;
                self.scroll
                    .scroll_to_item(self.index, ScrollStrategy::Nearest);
            }
            Next(forward) => {
                let n = self.voices.names.len();
                if n > 0 {
                    self.voices.selected =
                        (self.voices.selected + if forward { 1 } else { n - 1 }) % n;
                    self.voices.index_voice();
                    self.voice_field(w, cx)
                }
            }
            Listen => {
                let (_, a, b, _) = self.voices.item().ok_or("no_voice_selected")?;
                self.stop();
                if self.video.native.is_some() {
                    self.native_seek(a, Some(b))
                } else {
                    self.player = Some(
                        command("ffplay")
                            .args([
                                "-nodisp",
                                "-autoexit",
                                "-ast",
                                &format!("a:{}", self.audio_index()),
                                "-ss",
                                &format!("{a}ms"),
                                "-t",
                                &format!("{}ms", b - a),
                                "-i",
                            ])
                            .arg(self.audio.as_ref().ok_or("No audio")?)
                            .spawn()
                            .map_err(|e| e.to_string())?,
                    );
                    self.fallback_clock(a, b, w, cx)
                }
            }
            Match => {
                let db = bank()?;
                if db.is_empty() {
                    return Ok(tr("no_profiles_enter_a_name_and_choose_save").into());
                }
                let before = self.voices.names.clone();
                self.voices.suggestions(&db);
                self.refresh_voice_names(w, cx);
                let n = self
                    .voices
                    .names
                    .iter()
                    .filter(|(k, v)| before.get(*k) != Some(*v))
                    .count();
                self.voice_field(w, cx);
                return Ok(format!(
                    "{} • {n}",
                    tr("new_voice_profile_matches")
                ));
            }
            Remember | Forget => {
                let (id, _, _, total) = self.voices.item().ok_or("no_voice_selected")?;
                let name = self.voices.names[&id].clone();
                if name.starts_with("SPEAKER_") {
                    return Err(tr("enter_an_actor_name").into());
                }
                let mut db = bank()?;
                if matches!(op, Remember) {
                    if total < 8000 {
                        return Err(tr("at_least_8_seconds_of_speech_are_required").into());
                    }
                    let v = self.voices.data.1.get(&id).ok_or("Missing voice embedding")?;
                    let entry = db.entry(name.clone()).or_default();
                    if !entry.contains(v) {
                        entry.push(v.clone())
                    }
                } else if self.voices.delete.take().as_ref() != Some(&name) {
                    self.voices.delete = Some(name.clone());
                    return Ok(format!(
                        "{} • {name}",
                        tr("click_remove_profile_again_to_delete_all_samples")
                    ));
                } else if db.remove(&name).is_none() {
                    return Err(tr("profile_not_found").into());
                }
                fs::create_dir_all(home())
                    .and_then(|_| save(&home().join("profiles.json"), &serde_json::to_vec(&db)?))
                    .map_err(|e| e.to_string())?;
                self.voices.profiles = db.keys().cloned().collect();
                return Ok(format!(
                    "{} • {name}",
                    if matches!(op, Remember) {
                        tr("profile_saved")
                    } else {
                        tr("profile_removed")
                    }
                ));
            }
            Convert | ApplyNames => {
                if self.draft(cx)? != *self.current() {
                    return Err("Apply the current subtitle edit first".into());
                }
                if matches!(op, Convert) {
                    if self.ass.is_some() {
                        return Err("Already in ASS format".into());
                    }
                    let (doc, template) = Ass::parse(include_str!("../speakers/default.ass"))?;
                    self.checkpoint();
                    for row in &mut self.rows {
                        let old = row.3.take();
                        row.3 = template[0].3.clone();
                        if let Some(old) = old {
                            let e = row.ensure_actor();
                            e.actor = old.actor;
                            e.voice = old.voice;
                        }
                    }
                    self.ass = Some(doc);
                    self.name = PathBuf::from(&self.name)
                        .with_extension("ass")
                        .to_string_lossy()
                        .into_owned();
                    self.load(w, cx);
                    return Ok(tr("converted_to_ass_save_as_a_new_file").into());
                }
                let mut rows = self.rows.clone();
                if self.ass.is_none() {
                    for row in &mut rows {
                        row.ensure_actor();
                    }
                }
                let count = self.voices.update_names(&mut rows) + self.voices.assign(&mut rows);
                if count > 0 {
                    self.checkpoint();
                    self.rows = rows;
                    self.load(w, cx)
                }
                return Ok(format!(
                    "{} • {} • {}",
                    i18n::counted("assigned", count),
                    i18n::counted("to_review", self.voices.review.len()),
                    tr("undo_to_revert_assignments")
                ));
            }
        }
        Ok(String::new())
    }
    fn voice_button(&self, label: &'static str, op: Op, cx: &mut Context<Self>) -> Button {
        ui_button(label, cx)
            .label(tr(label))
            .on_click(cx.listener(move |this, _, w, cx| {
                this.message = this.voice_op(op, w, cx).unwrap_or_else(|e| e);
                cx.notify();
            }))
    }
    pub fn toggle_voices(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.message = self.voice_op(Op::Toggle, w, cx).unwrap_or_else(|e| e);
        if self.prefs.panel {
            w.focus(&self.cinema_focus, cx)
        }
        cx.notify()
    }
    fn voice_options(&self, policy: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (key, title, options, index) = if policy {
            (
                "voice-policy",
                "assignment",
                ["balanced", "conservative", "aggressive"],
                self.voices.policy,
            )
        } else {
            (
                "voice-mode",
                "device",
                ["Auto CPU/GPU", "cpu_only", "DirectML"],
                if cfg!(windows) { self.voices.mode } else { 1 },
            )
        };
        let view = cx.weak_entity();
        controls::dropdown(
            key,
            format!("{} · {}", tr(title), tr(options[index])),
            false,
            cx,
        )
        .border_1()
        .border_color(cx.theme().border)
        .dropdown_menu(move |mut menu, _, _| {
            for (i, label) in options.iter().enumerate() {
                if !policy && !cfg!(windows) && i != 1 {
                    continue;
                }
                let view = view.clone();
                menu = menu.item(PopupMenuItem::new(tr(label)).checked(i == index).on_click(
                    move |_, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            if policy {
                                this.voices.policy = i
                            } else {
                                this.voices.mode = i
                            }
                            cx.notify()
                        });
                    },
                ));
            }
            menu
        })
    }
    pub(super) fn profile_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        use Op::*;
        let view = cx.weak_entity();
        let names = self.voices.profiles.clone();
        let ready = !self.voices.names.is_empty();
        let busy = self.jobs[SLOT].is_some() || self.loading || self.prefs.installing;
        let audio = self.audio.is_some();
        controls::dropdown("voice-profiles", tr("profiles").into(), false, cx)
            .disabled(busy)
            .dropdown_menu(move |mut menu, _, _| {
                for (label, op, enabled) in [
                    ("open_sample", Restore(true), audio),
                    ("open_result", Restore(false), audio),
                    ("remove_profile", Forget, ready && !names.is_empty()),
                ] {
                    let v = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(tr(label))
                            .disabled(!enabled || busy)
                            .on_click(move |_, w, cx| {
                                let _ = v.update(cx, |this, cx| {
                                    this.message = this.voice_op(op, w, cx).unwrap_or_else(|e| e);
                                    cx.notify()
                                });
                            }),
                    );
                }
                if ready && !names.is_empty() {
                    menu = menu.separator().label(tr("saved_profiles"));
                    for name in &names {
                        let name = name.clone();
                        let v = view.clone();
                        menu = menu.item(PopupMenuItem::new(name.clone()).on_click(
                            move |_, w, cx| {
                                let _ = v.update(cx, |this, cx| {
                                    this.voice_name
                                        .update(cx, |f, cx| f.set_value(name.clone(), w, cx));
                                    cx.notify()
                                });
                            },
                        ));
                    }
                }
                menu.scrollable(true).max_h(px(320.))
            })
    }

    pub fn voice_panel(&self, cx: &mut Context<Self>) -> Div {
        use Op::*;
        let v = &self.voices;
        let busy = self.jobs[SLOT].is_some();
        let item = v.item().filter(|_| !busy && !self.loading);
        let ready = item.is_some();
        let range_changed = v.full_range == v.preview;
        let can_apply = ready && !self.rows.is_empty();
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let section = |title: &'static str, enabled: bool| {
            bar().flex_wrap().child(
                cell(tr(title), 104.)
                    .text_color(if enabled { fg } else { muted })
                    .font_weight(FontWeight::SEMIBOLD),
            )
        };
        let mut source = section("1_source", true);
        if busy {
            source = source
                .child(self.voice_button("cancel_analysis", Cancel, cx))
                .child(i18n::translate(&v.status.lock().unwrap()).to_owned());
        } else {
            let view = cx.weak_entity();
            let count = v.count;
            let speakers = controls::dropdown(
                "voice-count",
                format!(
                    "{} · {}",
                    tr("speakers_2"),
                    if count == 0 {
                        "Auto".into()
                    } else {
                        count.to_string()
                    }
                ),
                false,
                cx,
            )
            .border_1()
            .border_color(cx.theme().border)
            .dropdown_menu(move |mut menu, _, _| {
                for i in 0..=100 {
                    let view = view.clone();
                    let label = if i == 0 { "Auto".into() } else { i.to_string() };
                    menu = menu.item(PopupMenuItem::new(label).checked(count == i).on_click(
                        move |_, _, cx| {
                            let _ = view.update(cx, |this, cx| {
                                this.voices.count = i;
                                cx.notify()
                            });
                        },
                    ));
                }
                menu.scrollable(true).max_h(px(300.))
            });
            let mut range = bar()
                .gap_0()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border);
            for (full, label) in [(false, "first_5_min"), (true, "entire_video")] {
                range = range.child(
                    ui_button(label, cx)
                        .label(tr(label))
                        .indicate(full == v.full_range, cx)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.voices.full_range = full;
                            cx.notify()
                        })),
                );
            }
            let analyze = self
                .voice_button("analyze", if v.full_range { Full } else { Preview }, cx)
                .disabled(self.loading || self.audio.is_none() || self.prefs.installing)
                .when(!can_apply || range_changed, |b| b.primary());
            source = source
                .child(self.audio_menu("voice-audio", cx))
                .child(range)
                .child(speakers)
                .child(self.voice_options(false, cx))
                .child(analyze);
        }
        let mut voices = section("2_voices", ready);
        let mut apply = section("3_apply", ready);
        if let Some((id, a, b, total)) = item {
            let view = cx.weak_entity();
            let selected = v.selected;
            let score = v
                .scores
                .get(&id)
                .map(|s| format!(" · {:.0}%", s * 100.))
                .unwrap_or_default();
            let picker = controls::dropdown(
                "voice-picker",
                format!("{id} · {:.1} s{score}", total as f64 / 1000.),
                false,
                cx,
            )
            .border_1()
            .border_color(rgb(color(&id)))
            .tooltip(tr("select_a_voice_to_hear_a_sample"))
            .dropdown_menu(move |mut menu, _, cx| {
                let Some(editor) = view.upgrade() else {
                    return menu;
                };
                let editor = editor.read(cx);
                let v = &editor.voices;
                let mut totals = BTreeMap::<&str, u64>::new();
                for (a, b, id) in &v.data.0 {
                    *totals.entry(id.as_str()).or_default() += b - a;
                }
                for (i, (id, name)) in v.names.iter().enumerate() {
                    let name = if i == selected {
                        editor.voice_name.read(cx).value().trim().to_owned()
                    } else {
                        name.clone()
                    };
                    let label = if name.is_empty() || name == *id {
                        tr("unnamed")
                    } else {
                        &name
                    };
                    let seconds =
                        totals.get(id.as_str()).copied().unwrap_or_default() as f64 / 1000.;
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("▶  {id} · {label} · {seconds:.1} s"))
                            .checked(i == selected)
                            .on_click(move |_, w, cx| {
                                let _ = view.update(cx, |this, cx| {
                                    this.message =
                                        this.voice_op(Pick(i), w, cx).unwrap_or_else(|e| e);
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu.scrollable(true).max_h(px(320.))
            });
            voices = voices
                .child(
                    self.voice_button("‹", Next(false), cx)
                        .tooltip(tr("previous_voice")),
                )
                .child(picker)
                .child(
                    self.voice_button("›", Next(true), cx)
                        .tooltip(tr("next_voice")),
                )
                .child(self.voice_button("listen", Listen, cx).label(format!(
                    "▶  {} {:.1} s",
                    tr("sample"),
                    (b - a) as f64 / 1000.
                )))
                .child(
                    self.voice_button("line_2", Jump(false), cx)
                        .disabled(self.rows.is_empty()),
                )
                .child(
                    self.voice_button("line_3", Jump(true), cx)
                        .disabled(self.rows.is_empty()),
                )
                .child(tr("actor_name"))
                .child(
                    div()
                        .w(px(160.))
                        .child(Input::new(&self.voice_name).id("voice-name")),
                )
                .child(
                    self.voice_button("remember", Remember, cx)
                        .label(tr("save_profile"))
                        .disabled(total < 8000 || !v.data.1.contains_key(&id))
                        .tooltip(tr("a_profile_requires_at_least_8_seconds_of")),
                );
            apply = apply
                .child(tr(if v.preview {
                    "first_5_min"
                } else {
                    "entire_video"
                }))
                .child(
                    self.voice_button("match_profiles", Match, cx)
                        .disabled(v.profiles.is_empty()),
                )
                .child(self.voice_options(true, cx));
        } else {
            voices = voices.child(
                div()
                    .text_color(muted)
                    .child(tr("after_analysis_listen_to_each_voice_and_enter")),
            );
        }
        if self.subtitle_ext() == "srt" {
            apply = apply.child(
                self.voice_button("SRT → ASS", Convert, cx)
                    .disabled(busy || self.rows.is_empty()),
            );
        }
        apply = apply
            .child(
                self.voice_button("fill_actor_column", ApplyNames, cx)
                    .disabled(!can_apply)
                    .when(can_apply && !range_changed, |b| b.primary()),
            )
            .child(div().text_color(muted).child(tr("empty_actor_fields_only")));
        div()
            .flex()
            .flex_col()
            .px_2()
            .py_1()
            .gap_1()
            .bg(cx.theme().background)
            .child(source)
            .child(voices)
            .child(apply)
    }
}
#[cfg(test)]
mod tests {
    use super::{Ass, BTreeMap, Bank, Channels, Cue, Task, Voices, cache, fs, recognize, save};
    #[test]
    fn sample_duration_and_total_are_independent_of_pending_range() {
        let mut v = Voices::default();
        v.names.insert("A".into(), "Anna".into());
        v.data.0 = vec![
            (0, 1000, "A".into()),
            (1500, 3000, "B".into()),
            (3500, 13500, "A".into()),
        ];
        v.preview = true;
        v.full_range = true;
        assert_eq!(v.item(), Some(("A".into(), 3500, 11500, 11000)));
        assert!(v.preview);
    }
    #[test]
    fn auto_actor_ownership() {
        let mut v = Voices::default();
        v.session = 1;
        v.names.insert("A".into(), "SPEAKER_00".into());
        v.data.0 = vec![(1010, 2020, "A".into()), (2500, 3500, "A".into())];
        let mut rows = v.empty_cues(crate::media::Fps::parse("25/1"), None);
        assert_eq!((rows[0].0, rows[0].1), (1000, 2040));
        assert!(rows.iter().all(|r| r.2.is_empty()));
        rows[1].ensure_actor().actor = "Manual".into();
        v.names.insert("A".into(), "Anna".into());
        assert_eq!(v.update_names(&mut rows), 1);
        assert_eq!(rows[0].ensure_actor().actor, "Anna");
        assert_eq!(rows[1].ensure_actor().actor, "Manual");
        v.session = 2;
        v.names.insert("A".into(), "Bea".into());
        assert_eq!(v.update_names(&mut rows), 0);
        v.preview = true;
        assert!(v.covers_range(Some((0, 300000))));
        assert!(!v.covers_range(None));
        assert!(!v.covers_range(Some((0, 300001))));
    }
    #[test]
    fn clip_actors() {
        let mut v = Voices::default();
        v.names.insert("A".into(), "Anna".into());
        v.data.0 = vec![
            (20, 650, "A".into()),
            (1000, 2200, "A".into()),
            (2200, 4000, "B".into()),
        ];
        let clip = v.clip((1200, 3200)).unwrap();
        assert_eq!(clip.0, [(0, 1000, "Anna".into()), (1000, 2000, "B".into())]);
        let (_, rows) = Ass::parse(include_str!("../speakers/default.ass")).unwrap();
        let event = rows[0].3.clone();
        let mut new = [
            Cue(1200, 2200, "Hej".into(), event.clone()),
            Cue(2200, 3100, "Tam".into(), event),
        ];
        new[1].3.as_mut().unwrap().actor = "Jan".into();
        v.assign_clip(&clip, 1200, &mut new);
        assert_eq!(new[0].3.as_ref().unwrap().actor, "Anna");
        assert_eq!(new[1].3.as_ref().unwrap().actor, "Jan");
        let mut srt = [Cue(1200, 2200, "Hej".into(), None)];
        srt[0].ensure_actor();
        v.assign_clip(&clip, 1200, &mut srt);
        assert_eq!(srt[0].3.as_ref().unwrap().actor, "Anna");
        assert!(!srt[0].is_ass());
        assert_eq!(v.data.0.len(), 3);
    }
    #[test]
    fn overlap_and_preview() {
        let mut v = Voices::default();
        let (_, mut rows) = Ass::parse(include_str!("../speakers/default.ass")).unwrap();
        let row = rows[0].clone();
        for (a, b) in [(1000, 2000), (2000, 3000), (299999, 300001), (4000, 5000)] {
            rows.push(Cue(a, b, "text".into(), row.3.clone()))
        }
        rows[2].3.as_mut().unwrap().actor = "Ręcznie".into();
        v.preview = true;
        v.data.0 = vec![
            (0, 1000, "A".into()),
            (1000, 1500, "B".into()),
            (1500, 2000, "A".into()),
            (2000, 3000, "A".into()),
            (4000, 4300, "A".into()),
            (299900, 300001, "A".into()),
        ];
        v.names = BTreeMap::from([("A".into(), "Łukasz".into()), ("B".into(), "Ola".into())]);
        assert_eq!(v.assign(&mut rows), 1);
        assert_eq!(rows[0].3.as_ref().unwrap().actor, "Łukasz");
        assert!(v.uncertain(1000, 2000));
        assert_eq!(v.bars(1400, 200).len(), 2);
        v.policy = 2;
        assert_eq!(v.assign(&mut rows), 2);
        assert_eq!(rows[2].3.as_ref().unwrap().actor, "Ręcznie");
        assert_eq!(rows[3].3.as_ref().unwrap().actor, "");
    }
    #[test]
    fn profiles() {
        let mut db = Bank::from([("A".into(), vec![vec![1., 0.]])]);
        assert!(recognize(&[0., 1.], &db).is_none());
        assert_eq!(recognize(&[1., 0.], &db).unwrap().0, "A");
        db.insert("B".into(), vec![vec![1., 0.01]]);
        assert!(recognize(&[1., 0.], &db).is_none());
    }
    #[test]
    fn restore_checks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.mp4");
        fs::write(&path, "demo").unwrap();
        let p = cache(&path, 0, Channels::All, false, 0).unwrap();
        let mut job = Task {
            path,
            track: 0,
            ch: Channels::All,
            preview: false,
            count: 0,
            mode: 0,
            cancel: Default::default(),
            status: Default::default(),
        };
        save(&p, br#"[[[1,51,"SPEAKER_00"]],{},"CPU"]"#).unwrap();
        assert_eq!(job.execute(true).unwrap().0.0.len(), 1);
        job.preview = true;
        assert!(job.execute(true).is_err());
        job.preview = false;
        job.track = 1;
        assert!(job.execute(true).is_err());
        job.track = 0;
        save(&p, br#"[[[100,51,"SPEAKER_00"]],{},"CPU"]"#).unwrap();
        assert!(job.execute(true).is_err());
    }
}
