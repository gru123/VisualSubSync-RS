use super::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::{
    IndexPath,
    checkbox::Checkbox,
    select::{SearchableVec, Select as LanguageSelect, SelectEvent, SelectState},
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use vss_dark::audio::command;
use crate::whisper_device::Device;
const MODELS: &str = include_str!("../speakers/models.json");
type LanguagePicker = SelectState<SearchableVec<String>>;

fn language_picker(code: &str, w: &mut Window, cx: &mut Context<Editor>) -> Entity<LanguagePicker> {
    let mut items: Vec<_> = speech_languages::LANGUAGES
        .iter()
        .map(|&(id, key)| format!("{} · {id}", tr(key)))
        .collect();
    items.sort();
    items.insert(0, tr("auto_detect").to_string());
    let index = items
        .iter()
        .position(|label| label.split_whitespace().last() == Some(code))
        .unwrap_or(0);
    let picker = cx.new(|cx| {
        SelectState::new(
            SearchableVec::new(items),
            Some(IndexPath::new(index)),
            w,
            cx,
        )
        .searchable(true)
    });
    cx.subscribe(
        &picker,
        |_, _, _: &SelectEvent<SearchableVec<String>>, cx| cx.notify(),
    )
    .detach();
    picker
}

fn english_only(model: &str) -> bool {
    std::path::Path::new(model)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(model)
        .to_ascii_lowercase()
        .contains(".en")
}

fn use_voxrex(requested: bool, lang: &str, model: &str) -> bool {
    requested && lang == "sv" && !english_only(model)
}

#[derive(Default)]
struct Downloads {
    files: std::collections::HashSet<String>,
    roformer: (bool, bool),
}
impl Downloads {
    fn scan() -> Self {
        let files = fs::read_dir(crate::model_store::root().join("Whisper"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.path().is_file())
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .collect();
        Self {
            files,
            roformer: roformer::missing_components(),
        }
    }
    fn plan(
        &self,
        model: &str,
        bytes: Option<u64>,
        vad: bool,
        vox: bool,
        isolate: bool,
        device: Device,
    ) -> Vec<(String, u64)> {
        let runtime = device.runtime(cfg!(windows));
        let mut list = Vec::new();
        if let Some(size) = bytes
            && !self.files.contains(&format!("ggml-{model}.bin"))
        {
            list.push((model.to_owned(), size));
        }
        for (needed, file, label, size) in [
            (true, runtime.0, runtime.1, runtime.2),
            (vad, "ggml-silero-v6.2.0.bin", "Silero VAD", 885_098),
            (vox, "voxrex-fp32.onnx", "VoxRex", 1_262_343_050),
        ] {
            if needed && !self.files.contains(file) {
                list.push((label.into(), size));
            }
        }
        if isolate {
            if self.roformer.0 {
                list.push(("RoFormer".into(), 912_856_512));
            }
            if self.roformer.1 {
                list.push(("stems.cpp Vulkan".into(), 17_010_459));
            }
        }
        list
    }
}
fn file_size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.2} GB", bytes as f64 / 1e9)
    } else {
        format!("{:.1} MB", bytes as f64 / 1e6)
    }
}

type Lines = Vec<(u64, u64, String)>;
type Status = Arc<Mutex<String>>;
// Progress is per worker stage. Never estimate an overall percentage from wall time.
fn stage_progress(status: &str) -> Option<f32> {
    let last = status.split_whitespace().last()?;
    let value = if let Some(percent) = last.strip_suffix('%') {
        percent.parse::<f32>().ok()? / 100.
    } else {
        let (done, total) = last.split_once('/')?;
        done.parse::<f32>().ok()? / total.parse::<f32>().ok()?
    };
    (value > 0. && value <= 1.).then_some(value)
}
#[cfg(test)]
mod progress_tests {
    #[test]
    fn voxrex_requires_explicit_swedish() {
        for lang in ["auto", "en", "pl", "sv"] {
            assert_eq!(super::use_voxrex(true, lang, "large-v3"), lang == "sv");
            assert!(!super::use_voxrex(false, lang, "large-v3"));
            assert!(!super::use_voxrex(true, lang, "ggml-medium.en.bin"));
        }
    }

    #[test]
    fn downloads_follow_selection_and_cache() {
        let mut d = super::Downloads {
            roformer: (true, false),
            ..Default::default()
        };
        assert_eq!(d.plan("small", Some(123), true, true, true, super::Device::Auto).len(), 5);
        d.files.extend(
            ["ggml-small.bin", super::Device::Auto.runtime(cfg!(windows)).0, "ggml-silero-v6.2.0.bin"].map(String::from),
        );
        assert!(d.plan("small", Some(123), true, false, false, super::Device::Auto).is_empty());
        assert_eq!(
            d.plan("custom.bin", None, false, false, true, super::Device::Auto),
            vec![("RoFormer".into(), 912_856_512)]
        );
    }

    #[test]
    fn stage_values() {
        assert_eq!(super::stage_progress("Whisper Vulkan • 45%"), Some(0.45));
        assert_eq!(super::stage_progress("segmentation 2/8"), Some(0.25));
        for msg in ["PyTorch", "0%", "0/0", "4/0"] {
            assert_eq!(super::stage_progress(msg), None);
        }
    }
}
struct Review {
    lines: Lines,
    voices: Option<speakers::Output>,
    reused: bool,
}
#[derive(Clone, Default)]
struct Source {
    track: usize,
    center: bool,
    clean: Option<PathBuf>,
}
impl Source {
    fn channels(&self) -> Channels {
        if self.center && self.clean.is_none() {
            Channels::Center
        } else {
            Channels::All
        }
    }
    fn label(&self, streams: &media::Streams) -> String {
        let name = streams
            .audio
            .get(self.track)
            .map(|track| track.display_label(tr("audio.channels")))
            .unwrap_or_else(|| (self.track + 1).to_string());
        let kind = if self.clean.is_some() {
            "RoFormer · "
        } else {
            ""
        };
        let suffix = if self.center {
            format!(" · {}", tr("center"))
        } else {
            String::new()
        };
        format!("{kind}Audio {name}{suffix}")
    }
}
pub struct State {
    sources: Vec<Source>,
    source: Source,
    pub open: bool,
    pub isolate_only: bool,
    model: String,
    lang: Entity<LanguagePicker>,
    separation_rate: Option<f64>,
    downloads: Downloads,
    advanced: bool,
    token_found: bool,
    align: bool,
    diary: bool,
    clip_diary: bool,
    clip: Option<speech_clip::Clip>,
    reuse: bool,
    vad: bool,
    roformer: bool,
    voxrex: bool,
    diary_warning: Status,
    started: std::time::Instant,
    running: Option<Arc<AtomicBool>>,
    status: Status,
    review: Option<Review>,
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(c) = &self.running {
            c.store(true, Ordering::Relaxed)
        }
    }
}
impl State {
    fn cached(&self) -> Option<&PathBuf> {
        self.sources
            .iter()
            .find(|s| {
                s.track == self.source.track && s.center == self.source.center && s.clean.is_some()
            })
            .and_then(|s| s.clean.as_ref())
    }
    fn language(&self, cx: &App) -> String {
        self.lang
            .read(cx)
            .selected_value()
            .and_then(|v| v.rsplit_once(" · ").map(|(_, code)| code))
            .unwrap_or("auto")
            .to_owned()
    }
    fn diarize(&self) -> bool {
        if self.clip.is_some() {
            self.clip_diary
        } else {
            self.diary
        }
    }
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }
    pub(super) fn new(w: &mut Window, cx: &mut Context<Editor>) -> Self {
        Self {
            open: false,
            isolate_only: false,
            sources: vec![],
            source: Source::default(),
            model: "large-v3".into(),
            lang: language_picker("auto", w, cx),
            separation_rate: None,
            downloads: Default::default(),
            advanced: false,
            token_found: false,
            align: false,
            roformer: false,
            voxrex: false,
            diary: false,
            clip_diary: true,
            clip: None,
            reuse: true,
            vad: true,
            diary_warning: Default::default(),
            started: std::time::Instant::now(),
            running: None,
            status: Default::default(),
            review: None,
        }
    }
}
struct Work {
    device: Device,
    voice_over: bool,
    clip: Option<speech_clip::Clip>,
    vad: bool,
    voxrex: bool,
    path: PathBuf,
    track: usize,
    center: bool,
    model: String,
    lang: String,
    source: Option<Lines>,
    cancel: Arc<AtomicBool>,
    status: Status,
}
impl Work {
    fn execute(
        self,
        voices: Option<&speakers::Output>,
        python: PathBuf,
    ) -> Result<(Lines, Vec<u64>), String> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        *self.status.lock().unwrap() = "stt.prepare".into();
        let tmp = crate::model_store::tempdir().map_err(|e| e.to_string())?;
        let d = tmp.path();
        let put =
            |name: &str, data: &[u8]| fs::write(d.join(name), data).map_err(|e| e.to_string());
        put("transcribe.py", include_bytes!("../speakers/transcribe.py"))?;
        put("models.json", MODELS.as_bytes())?;
        if let Some(out) = voices
            && self.source.is_none()
        {
            put(
                "turns.json",
                &serde_json::to_vec(&out.0).map_err(|e| e.to_string())?,
            )?;
        }
        if let Some(ref rows) = self.source {
            put(
                "align.json",
                &serde_json::to_vec(rows).map_err(|e| e.to_string())?,
            )?
        }
        let mut ff = command("ffmpeg");
        speech_clip::input(&mut ff, &self.path, self.clip);
        ff.args(["-map", &format!("0:a:{}", self.track), "-vn", "-sn"]);
        if self.center {
            ff.args(["-af", "pan=mono|c0=FC"]);
        }
        ff.args(["-ac", "1", "-ar", "16000", "-f", "f32le"])
            .arg(d.join("audio.raw"));
        speakers::run(ff, d, &self.cancel, &self.status)?;
        if self.voxrex {
            put("voxrex.py", include_bytes!("../speakers/voxrex.py"))?;
        }
        let transcribe = |cpu: bool| {
            let mut py = command(&python.to_string_lossy());
            py.arg("-I")
                .arg(d.join("transcribe.py"))
                .arg(crate::model_store::root().join("Whisper"))
                .arg(&self.model)
                .arg(&self.lang);
            if self.voxrex {
                py.arg("--voxrex32");
            }
            if self.voice_over {
                py.arg("--voice-over");
            }
            if self.vad {
                py.arg("--vad");
            }
            if cpu {
                py.arg("--cpu");
            }
            speakers::run(py, d, &self.cancel, &self.status)
        };
        *self.status.lock().unwrap() = "stt.python".into();
        if let Err(first) = transcribe(self.device.cpu(cfg!(windows))) {
            if !self.device.retry(cfg!(windows), self.cancel.load(Ordering::Relaxed))
                || !d.join("whisper-gpu.active").is_file()
            {
                return Err(first);
            }
            // Discard the failed native process, but keep the decoded clip and speaker turns.
            let _ = fs::remove_file(d.join("loops.json"));
            put("status", b"Whisper Vulkan -> CPU")?;
            transcribe(true).map_err(|e| {
                if self.cancel.load(Ordering::Relaxed) {
                    e
                } else {
                    format!("CPU • {e} • Vulkan • {first}")
                }
            })?;
        }
        let data = fs::read(d.join("speech.json")).map_err(|e| e.to_string())?;
        let mut lines: Lines = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        if lines.is_empty()
            || lines.iter().any(|(a, b, _)| a >= b || *b >= 36_000_000_000)
            || self.source.is_some_and(|s| s.len() != lines.len())
        {
            return Err("Invalid speech recognition result".into());
        }
        let mut loops: Vec<u64> = fs::read(d.join("loops.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if let Some((start, end)) = self.clip {
            speech_clip::restore_times(&mut lines, (start, end));
            if lines.is_empty() {
                return Err("No speech in the selection".into());
            }
            for t in &mut loops {
                *t += start;
            }
        }
        Ok((lines, loops))
    }
}
impl Editor {
    pub(super) fn open_isolation(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.prepare_speech(None, w, cx);
        self.speech.isolate_only = true;
        self.speech.source.clean = None;
    }
    pub fn open_speech(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.prepare_speech(None, w, cx)
    }
    pub(super) fn transcribe_voices(
        &mut self,
        preview: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ms = self.streams.duration_ms;
        self.prepare_speech(
            preview.then_some((0, if ms == 0 { 300000 } else { ms.min(300000) })),
            w,
            cx,
        );
        self.speech.reuse = true;
        if preview {
            self.speech.clip_diary = true;
        } else {
            self.speech.diary = true;
        }
    }
    fn prepare_speech(
        &mut self,
        clip: Option<speech_clip::Clip>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.speech.isolate_only = false;
        self.speech.advanced = false;
        self.speech.token_found = setup::token_found();
        self.speech.clip = clip;
        self.speech.sources = self.speech_sources(clip);
        self.speech.source = self
            .speech
            .sources
            .iter()
            .find(|s| {
                s.track == self.track
                    && match self.external_audio() {
                        Some(p) => s.clean.as_ref() == Some(p),
                        None => s.clean.is_none() && s.channels() == self.channels,
                    }
            })
            .cloned()
            .unwrap_or(Source {
                track: self.track,
                ..Default::default()
            });
        self.speech.roformer = false;
        if self.rows.is_empty() {
            self.speech.align = false;
        }
        self.stop();
        let code = self.speech.language(cx);
        self.speech.lang = language_picker(&code, w, cx);
        self.speech.separation_rate = roformer::rate();
        self.speech.downloads = Downloads::scan();
        self.speech.open = true;
        self.message.clear();
        w.focus(&self.cinema_focus, cx);
        cx.notify()
    }
    pub(super) fn open_clip_speech(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.nav.mode.locked() {
            return;
        }
        let Some(range) = self.timeline.selection.filter(|(a, b)| b > a) else {
            return;
        };
        self.prepare_speech(Some(range), w, cx);
        self.speech.align = false;

        self.speech.reuse = self.voices.clip(range).is_some();
    }
    fn change_speech_range(&mut self, clip: Option<speech_clip::Clip>) {
        let diarize = self.speech.diarize();
        let sources = self.speech_sources(clip);
        let s = &mut self.speech;
        if s.source.clean.is_some()
            && !sources.iter().any(|src| {
                src.clean == s.source.clean
                    && src.track == s.source.track
                    && src.center == s.source.center
            })
        {
            self.message =
                tr("roformer_track_unavailable_please_select_the_source_again").to_owned();
            return;
        }
        self.message.clear();
        s.sources = sources;
        s.clip = clip;
        if s.isolate_only {
            return;
        }
        if clip.is_some() {
            s.align = false;
            s.clip_diary = diarize
        } else {
            s.diary = diarize
        }
    }
    fn speech_sources(&self, clip: Option<speech_clip::Clip>) -> Vec<Source> {
        let mut sources = Vec::new();
        let path = self.media.as_ref().or(self.audio.as_ref());
        for track in 0..self.streams.audio.len().max(self.track + 1) {
            for center in [false, true] {
                if center && !self.streams.audio.get(track).is_some_and(|t| t.center) {
                    continue;
                }
                sources.push(Source {
                    track,
                    center,
                    clean: None,
                });
                if let Some(clean) = path.and_then(|p| roformer::available(p, track, center, clip))
                {
                    sources.push(Source {
                        track,
                        center,
                        clean: Some(clean),
                    });
                }
            }
        }
        sources
    }
    fn speech_source_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = &self.speech;
        let view = cx.entity().downgrade();
        let current = state.source.label(&self.streams);
        let options = state
            .sources
            .iter()
            .filter(|src| !state.isolate_only || src.clean.is_none())
            .map(|src| {
                (
                    src.label(&self.streams),
                    src.clone(),
                    src.track == state.source.track
                        && src.center == state.source.center
                        && src.clean == state.source.clean,
                )
            })
            .collect::<Vec<_>>();
        controls::field_dropdown("speech-audio", current, false, cx)
            .border_1()
            .border_color(cx.theme().border)
            .disabled(state.running.is_some() || state.review.is_some() || self.dialog)
            .dropdown_menu(move |mut m, _, _| {
                m = m.scrollable(true).max_h(px(320.));
                for (label, src, checked) in options.iter().cloned() {
                    let view = view.clone();
                    m = m.item(PopupMenuItem::new(label).checked(checked).on_click(
                        move |_, _, cx| {
                            let _ = view.update(cx, |this, cx| {
                                if this.speech.running.is_some() || this.speech.review.is_some() {
                                    return;
                                }
                                this.speech.source = src.clone();
                                if src.clean.is_some() {
                                    this.speech.roformer = false;
                                }
                                this.message.clear();
                                cx.notify();
                            });
                        },
                    ));
                }
                m
            })
    }
    fn launch_speech(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !model_store::ensure(w, cx, Self::launch_speech) {
            return;
        }
        if let Err(e) = self.speech_start(cx) {
            self.message = e
        }
        cx.notify()
    }
    fn speech_start(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        if self.rows.is_empty() {
            self.speech.align = false;
        }
        let draft = self.draft(cx)?;
        let clip = self.speech.clip;
        if let Some(range) = clip {
            if !self.rows.is_sorted_by_key(|r| r.0) {
                return Err(tr("subtitles_must_be_in_chronological_order").into());
            }
            if self.loaded || self.dirty || !draft.2.trim().is_empty() {
                speech_clip::bounds(&self.rows, range)
                    .ok_or(tr("extend_the_selection_to_include_complete_subtitles"))?;
            }
        }
        // Deleting every cue marks the document dirty, but STT has no cues to replace.
        if clip.is_none()
            && !self.speech.align
            && !self.rows.is_empty()
            && (self.dirty || draft != *self.current())
        {
            return Err("Save your changes before creating a new transcript.".into());
        }
        let lang = if english_only(&self.speech.model) {
            "en".to_owned()
        } else {
            self.speech.language(cx)
        };
        let selected = self.audio.clone().ok_or("select_an_audio_track")?;
        let path = self.media.clone().unwrap_or(selected);
        let src = self.speech.source.clone();
        let track = src.track;
        let channels = src.channels();
        let isolate = self.speech.roformer && src.clean.is_none();
        let reuse = self.speech.reuse
            && track == self.track
            && channels == self.channels
            && self.external_audio() == src.clean.as_ref()
            && self.voices.covers_range(clip)
            && !isolate;
        // Never start an expensive separation if the dialog promised a cache hit.
        if let Some(file) = src
            .clean
            .as_ref()
            .or_else(|| if isolate { self.speech.cached() } else { None })
            && roformer::available(&path, track, src.center, clip).as_ref() != Some(file)
        {
            self.speech.sources = self.speech_sources(clip);
            self.speech.source.clean = None;
            self.speech.roformer = false;
            return Err(tr("roformer_track_unavailable_please_select_the_source_again").into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new("FFmpeg • preparing audio".to_owned()));
        let mut job = Work {
            device: self.prefs.whisper_device,
            voice_over: self.prefs.voice_over && !self.speech.align,
            clip,
            vad: self.speech.vad,

            voxrex: use_voxrex(
                cfg!(windows) && self.speech.voxrex,
                &lang,
                &self.speech.model,
            ),
            path,
            track,
            center: channels == Channels::Center,
            model: self.speech.model.clone(),
            lang,
            source: self.speech.align.then(|| {
                let mut rows = self.rows.clone();
                if let Some(row) = rows.get_mut(self.index) {
                    *row = draft;
                }
                rows.into_iter().map(|r| (r.0, r.1, r.2)).collect()
            }),
            cancel: cancel.clone(),
            status: status.clone(),
        };
        let diary = self.speech.diarize().then(|| {
            self.speech_diary(track, channels, clip, reuse, cancel.clone(), status.clone())
        });
        self.speech.started = std::time::Instant::now();
        self.speech.running = Some(cancel.clone());
        cx.notify();
        self.speech.status = status.clone();
        let diary_warning = Status::default();
        self.speech.diary_warning = diary_warning.clone();
        self.message.clear();
        let language = i18n::current();
        let failed = tr("stt.failed");
        let keep = tr("stt.keep");
        let loop_label = tr("possible_loops_in_chunks_starting_at");
        let task = cx.background_executor().spawn(async move {
            let clean = if isolate {
                Some(roformer::separate(
                    &job.path,
                    track,
                    job.center,
                    job.clip,
                    &job.cancel,
                    &job.status,
                )?)
            } else {
                src.clean
            };
            if let Some(file) = &clean {
                job.path = file.clone();
                job.track = 0;
                job.center = false;
            }
            let python = if job.voxrex {
                setup::voxrex_python(&status)?
            } else {
                setup::speech_python(&status)?
            };
            if job.cancel.load(Ordering::Relaxed) {
                return Err("cancelled".to_owned());
            }
            let mut warning = String::new();
            let mut voices = None;
            if let Some(d) = diary {
                *status.lock().unwrap() = "diarization_ffmpeg".into();
                match d(clean.clone()) {
                    Ok(v) => voices = Some(v),
                    Err(e) => {
                        warning = format!("{failed} • {}. {keep}", language.message(&e));
                        *diary_warning.lock().unwrap() = warning.clone();
                    }
                }
            }
            let (lines, loops) = job
                .execute(voices.as_ref(), python)
                .map_err(|e| format!("{warning} {}", language.message(&e)).trim().to_owned())?;
            if !loops.is_empty() {
                warning.push_str(&format!(
                    " {loop_label} {}",
                    loops.into_iter().map(stamp).collect::<Vec<_>>().join(", ")
                ));
            }
            Ok::<_, String>((
                Review {
                    lines,
                    voices,
                    reused: reuse,
                },
                warning,
                clean,
            ))
        });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |this, cx| {
                this.speech.running = None;
                if cancel.load(Ordering::Relaxed) {
                    this.speech.sources = this.speech_sources(clip);
                    this.speech.separation_rate = roformer::rate();
                    this.speech.downloads = Downloads::scan();
                    this.message = "cancelled".into()
                } else {
                    match result {
                        Ok((r, warn, clean)) => {
                            this.speech.source.clean = clean.clone();
                            this.speech.roformer = false;
                            if this.track != track
                                || this.channels != channels
                                || this.external_audio() != clean.as_ref()
                            {
                                this.analyze_source(track, channels, this.filter, clean, cx);
                            }
                            this.speech.review = Some(r);
                            this.message = warn
                        }
                        Err(e) => {
                            this.speech.separation_rate = roformer::rate();
                            this.speech.downloads = Downloads::scan();
                            this.speech.sources = this.speech_sources(clip);
                            this.message = e
                        }
                    }
                }
                cx.notify()
            });
        })
        .detach();
        self.refresh_speech_progress(cx);
        Ok(())
    }
    fn refresh_speech_progress(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                if !matches!(
                    weak.update(cx, |this, cx| {
                        if this.speech.running.is_none() {
                            return false;
                        }
                        cx.notify();
                        true
                    }),
                    Ok(true)
                ) {
                    break;
                }
            }
        })
        .detach();
    }
    fn start_isolation(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !model_store::ensure(w, cx, Self::start_isolation) {
            return;
        }
        if self.speech.busy() || self.loading {
            return;
        }
        let Some(path) = self.media.clone().or_else(|| self.audio.clone()) else {
            return;
        };
        let source = self.speech.source.clone();
        let clip = self.speech.clip;
        let cancel = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new("RoFormer".to_owned()));
        self.speech.started = std::time::Instant::now();
        self.speech.running = Some(cancel.clone());
        self.speech.status = status.clone();
        self.speech.diary_warning = Default::default();
        self.message.clear();
        let track = source.track;
        let cached = self.speech.cached().cloned();
        let worker = cancel.clone();
        let task = cx.background_executor().spawn(async move {
            if cached.is_some() && roformer::available(&path, track, source.center, clip) != cached
            {
                return Err(
                    "roformer_track_unavailable_please_select_the_source_again".to_string(),
                );
            }
            roformer::separate(&path, track, source.center, clip, &worker, &status)
        });
        cx.spawn_in(w, async move |weak, cx| {
            let result = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.speech.running = None;
                    this.speech.sources = this.speech_sources(clip);
                    if cancel.load(Ordering::Relaxed) {
                        this.message = tr("cancelled").into();
                    } else {
                        match result {
                            Ok(file) => {
                                this.close_speech(w, cx);
                                this.analyze_source(
                                    track,
                                    Channels::All,
                                    this.filter,
                                    Some(file),
                                    cx,
                                );
                            }
                            Err(e) => this.message = i18n::translate(&e).into(),
                        }
                    }
                    cx.notify();
                })
            });
        })
        .detach();
        self.refresh_speech_progress(cx);
        cx.notify();
    }
    fn apply_clip(
        &mut self,
        clip: speech_clip::Clip,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let draft = self.draft(cx)?;
        let review = self.speech.review.as_ref().ok_or("No result")?;
        let mut rows = self.rows.clone();
        if let Some(row) = rows.get_mut(self.index) {
            *row = draft.clone();
        }
        if !self.loaded && !self.dirty && draft.2.trim().is_empty() {
            rows.clear();
        }
        let range = speech_clip::bounds(&rows, clip)
            .ok_or(tr("extend_the_selection_to_include_complete_subtitles"))?;
        let count = review.lines.len();
        let new = review
            .lines
            .iter()
            .map(|(a, b, t)| Cue(*a, *b, t.clone(), None))
            .collect();
        let first = speech_clip::replace(&mut rows, range, new);
        if self.rows.is_empty()
            && let Some(doc) = &self.ass
        {
            for r in &mut rows {
                r.3 = Some(doc.blank_event());
            }
        }
        if let Some(out) = &review.voices {
            for row in &mut rows[first..first + count] {
                row.ensure_actor();
            }
            if review.reused {
                self.voices.assign(&mut rows[first..first + count]);
            } else {
                self.voices
                    .assign_clip(out, clip.0, &mut rows[first..first + count]);
            }
        }
        project::shift(&mut rows, self.tc, self.tc)?;
        self.stop();
        if let Some(row) = self.rows.get_mut(self.index) {
            *row = draft;
        }
        self.checkpoint();
        self.rows = rows;
        self.index = first;
        self.loaded = true;
        self.selection = Default::default();
        self.video.invalidate();
        self.close_speech(w, cx);
        self.load(w, cx);
        self.scroll.scroll_to_item(first, ScrollStrategy::Center);
        self.message = format!("{} • {count}", tr("selection_transcript"));
        Ok(())
    }
    fn speech_apply(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        if self.nav.mode.locked() {
            return Err(tr("subtitle_times_are_locked").into());
        }
        if let Some(clip) = self.speech.clip {
            return self.apply_clip(clip, w, cx);
        }
        let draft = self.draft(cx)?;
        let review = self.speech.review.as_ref().ok_or("No result")?;
        let mut rows = self.rows.clone();
        if let Some(row) = rows.get_mut(self.index) {
            *row = draft;
        }
        if self.speech.align {
            if rows.len() != review.lines.len() {
                return Err("Subtitles changed".into());
            }
            for (cue, (a, b, _)) in rows.iter_mut().zip(&review.lines) {
                cue.0 = *a;
                cue.1 = *b
            }
        } else {
            rows = review
                .lines
                .iter()
                .map(|(a, b, t)| Cue(*a, *b, t.clone(), None))
                .collect()
        }
        let text_ext = self.subtitle_ext();
        let mut template = None;
        if review.voices.is_some() && self.ass.is_none() {
            for row in &mut rows {
                row.ensure_actor();
            }
        } else if review.voices.is_some() && (!self.speech.align || self.ass.is_none()) {
            let (doc, example) = Ass::parse(include_str!("../speakers/default.ass"))?;
            for r in &mut rows {
                r.3 = example[0].3.clone()
            }
            template = Some(doc)
        }
        project::shift(&mut rows, self.tc, self.tc)?;
        let review = self.speech.review.take().unwrap();
        if self.speech.align {
            if !self.rows.is_empty() && self.rows[self.index] != self.draft(cx)? {
                self.checkpoint();
                self.rows[self.index] = self.draft(cx)?;
            }
            self.checkpoint()
        } else {
            self.stop();
            self.video.invalidate();
            self.ass = None;
            self.raw_times.clear();
            self.actor_slots.take();
            self.history.clear();
            self.redo.clear();
            self.selection = Default::default();
            self.index = 0;
            self.timeline.selection = None;
            self.timeline.cursor = None;
            self.timeline.offset = None;
            self.prefs.document(None);
            self.name = self
                .media
                .as_ref()
                .or(self.audio.as_ref())
                .unwrap()
                .with_extension(format!(
                    "whisper.{}",
                    if text_ext == "ass" { "srt" } else { text_ext }
                ))
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
        }
        if let Some(doc) = template {
            self.ass = Some(doc);
            self.name = PathBuf::from(&self.name)
                .with_extension("ass")
                .to_string_lossy()
                .into_owned();
        }
        self.rows = rows;
        self.dirty = true;
        self.loaded = true;
        self.snap();
        self.message = i18n::counted("count.subtitles", self.rows.len());
        if let Some(out) = review.voices {
            let n = if review.reused {
                self.voices.assign(&mut self.rows)
            } else {
                self.accept_speakers(out, w, cx)
            };
            self.message
                .push_str(&format!(" • {}: {n}", tr("stt.actors")))
        }
        self.speech.open = false;
        self.load(w, cx);
        self.scroll
            .scroll_to_item(self.index, ScrollStrategy::Center);
        w.focus(&self.list_focus, cx);
        Ok(())
    }
    pub fn close_speech(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.speech.clip = None;
        self.speech.review = None;
        self.speech.open = false;
        self.message.clear();
        w.focus(&self.list_focus, cx);
        cx.notify()
    }
    pub(super) fn speech_panel(&self, cx: &mut Context<Self>) -> (f32, AnyElement) {
        let mut height = 620.;
        let panel = self.speech_body(&mut height, cx);
        (height, panel.into_any_element())
    }
    fn speech_body(&self, height: &mut f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let s = &self.speech;
        let panel = div()
            .id("speech-options")
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .size_full()
            .p_4()
            .gap_2()
            .text_color(cx.theme().foreground)
            .track_focus(&self.cinema_focus)
            .when(!self.message.is_empty(), |d| {
                let message = i18n::message(&self.message).into_owned();
                d.child(bar()
                    .child(div().flex_1().min_w_0().whitespace_normal()
                        .text_color(cx.theme().warning).child(message.clone()))
                    .child(controls::copy_message("copy-speech-error", message, cx)))
            });
        let panel = panel.when_some(s.clip, |d, (a, b)| {
            d.child(format!(
                "{} • {} – {}",
                tr("range"),
                self.display_time(a),
                self.display_time(b)
            ))
        });
        if let Some(cancel) = s.running.clone() {
            *height = 260.;
            let elapsed = s.started.elapsed();
            let status = s.status.lock().unwrap().clone();
            let warning = s.diary_warning.lock().unwrap().clone();
            let fraction = stage_progress(&status);
            let mut fill = div()
                .absolute()
                .h_full()
                .rounded_sm()
                .bg(cx.theme().success)
                .w(relative(fraction.unwrap_or(0.25)));
            if fraction.is_none() {
                fill = fill.left(relative(0.375 * (1. + (elapsed.as_secs_f32() * 2.5).sin())));
            }
            return panel
                .child(format!(
                    "{} • {:02}:{:02}",
                    tr("elapsed_time"),
                    elapsed.as_secs() / 60,
                    elapsed.as_secs() % 60
                ))
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .w_full()
                        .h(px(8.))
                        .rounded_sm()
                        .bg(cx.theme().border)
                        .child(fill),
                )
                .child(i18n::translate(&status).to_owned())
                .when(!warning.is_empty(), |panel| panel.child(bar()
                    .child(div().flex_1().min_w_0().whitespace_normal()
                        .text_color(cx.theme().warning).child(warning.clone()))
                    .child(controls::copy_message("copy-diary-warning", warning, cx))))
                .child(
                    ui_button("speech-stop", cx)
                        .tooltip(tr("cancel_audio_analysis"))
                        .label(tr("cancel"))
                        .on_click(move |_, _, _| cancel.store(true, Ordering::Relaxed)),
                );
        }
        let close = ui_button("speech-back", cx)
            .tooltip(if s.review.is_some() {
                tr("discard_the_result_and_return_to_the_editor")
            } else {
                tr("cancel")
            })
            .label(tr("discard_and_return"))
            .disabled(self.dialog)
            .on_click(cx.listener(|this, _, w, cx| this.close_speech(w, cx)));
        if let Some(r) = &s.review {
            let align = s.align;
            let changed = r
                .lines
                .iter()
                .zip(&self.rows)
                .filter(|((a, b, _), row)| (*a, *b) != (row.0, row.1))
                .count();
            return panel
                .child(if let Some(clip) = s.clip {
                    let n = if self.loaded || self.dirty {
                        speech_clip::bounds(&self.rows, clip).map_or(0, |r| r.len())
                    } else {
                        0
                    };
                    format!("{} {n} → {}", tr("subtitles_in_selection"), r.lines.len())
                } else if align {
                    format!("{} • {changed}/{}", tr("stt.adjusted"), r.lines.len())
                } else {
                    i18n::counted("stt.replace", r.lines.len())
                })
                .child(
                    bar().child(close).child(
                        ui_button("speech-apply", cx)
                            .disabled(self.loading)
                            .tooltip(tr("apply_the_result_to_the_subtitle_list"))
                            .label(tr("apply_result"))
                            .indicate(true, cx)
                            .on_click(cx.listener(|this, _, w, cx| {
                                if let Err(e) = this.speech_apply(w, cx) {
                                    this.message = e
                                }
                                cx.notify()
                            })),
                    ),
                )
                .child(
                    div()
                        .id("speech-lines")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .children(
                            r.lines
                                .iter()
                                .enumerate()
                                .take(if s.clip.is_some() { usize::MAX } else { 250 })
                                .map(|(i, (a, b, t))| {
                                    let before = if align {
                                        format!(
                                            "{} – {}   →   ",
                                            self.display_time(self.rows[i].0),
                                            self.display_time(self.rows[i].1)
                                        )
                                    } else {
                                        String::new()
                                    };
                                    div().py_1().child(format!(
                                        "{before}{} – {}    {t}",
                                        self.display_time(*a),
                                        self.display_time(*b)
                                    ))
                                }),
                        ),
                )
                .child(if s.clip.is_some() {
                    tr("only_subtitles_in_the_selection_will_change_undo")
                } else {
                    tr("preview_of_up_to_250_rows_changes_apply")
                });
        }
        let view = cx.entity().downgrade();
        let current = s.model.clone();
        let model_label = std::path::Path::new(&current)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&current)
            .to_owned();
        let models = controls::field_dropdown("speech-model", model_label, false, cx)
            .border_1()
            .border_color(cx.theme().border)
            .tooltip(s.model.clone())
            .dropdown_menu(move |mut m, _, _| {
                let data: serde_json::Value = serde_json::from_str(MODELS).unwrap();
                m = m.scrollable(true).max_h(px(360.));
                for (name, info) in data["models"].as_object().unwrap() {
                    let v = view.clone();
                    let key = name.clone();
                    m = m.item(
                        PopupMenuItem::new(format!(
                            "{name}    {} MB",
                            info[0].as_u64().unwrap() / 1000000
                        ))
                        .checked(current == key)
                        .on_click(move |_, _, cx| {
                            let _ = v.update(cx, |this, cx| {
                                this.speech.model = key.clone();
                                cx.notify()
                            });
                        }),
                    )
                }
                let view = view.clone();
                m.separator()
                    .item(
                        PopupMenuItem::new(tr("custom_bin")).on_click(move |_, w, cx| {
                            let _ = view.update(cx, |this, cx| {
                                if this.dialog {
                                    return;
                                }
                                this.dialog = true;
                                let picker = AsyncFileDialog::new()
                                    .set_parent(w)
                                    .add_filter("Whisper GGML", &["bin"]);
                                cx.spawn(async move |weak, cx| {
                                    let file = picker.pick_file().await;
                                    let _ = weak.update(cx, |this, cx| {
                                        this.dialog = false;
                                        if let Some(f) = file {
                                            this.speech.model =
                                                f.path().to_string_lossy().into_owned()
                                        }
                                        cx.notify()
                                    });
                                })
                                .detach();
                            });
                        }),
                    )
            });
        let lang = s.language(cx);
        let english = english_only(&s.model);
        let swedish = use_voxrex(cfg!(windows), &lang, &s.model);
        let clean = s.source.clean.is_some();
        let cached = s.cached().is_some();
        let reuse = s.diarize()
            && self.external_audio() == s.source.clean.as_ref()
            && s.source.track == self.track
            && s.source.channels() == self.channels
            && !s.roformer
            && self.voices.covers_range(s.clip);
        let registry: serde_json::Value = serde_json::from_str(MODELS).unwrap();
        let size = registry["models"]
            .get(s.model.as_str())
            .and_then(|v| v[0].as_u64());
        let downloads = s.downloads.plan(
            &s.model,
            size,
            s.vad,
            swedish && s.voxrex,
            s.roformer && !cached && !clean,
            self.prefs.whisper_device,
        );
        let needs_setup = s.diarize() && !(reuse && s.reuse) && !s.token_found;
        // The scrollable body keeps the controls reachable on small screens.
        let hints = [
            english,
            clean || s.roformer,
            s.roformer && !cached && !clean,
            needs_setup,
            !self.message.is_empty(),
        ]
        .into_iter()
        .filter(|v| *v)
        .count();
        let mut extent = 510. + hints as f32 * 30.;
        if s.align {
            extent -= 78.;
        } else if self.nav.mode.locked() {
            extent -= 40.;
        }
        if swedish {
            extent += 32.;
        }
        if reuse {
            extent += 32.;
        }
        if s.advanced {
            extent += 32. * (1 + downloads.len()) as f32;
            if cfg!(windows) && !s.isolate_only { extent += 38.; }
        }
        *height = extent;
        let summary = if downloads.is_empty() {
            tr("models_installed").to_owned()
        } else {
            format!(
                "{} · {} · {}",
                tr("will_download"),
                file_size(downloads.iter().map(|(_, n)| *n).sum()),
                downloads
                    .iter()
                    .map(|(label, _)| label.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let segment = || bar().gap_0().border_1().border_color(border).rounded_md();
        let section = |label| {
            div()
                .mt_1()
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr(label))
        };
        let field = |label| bar().child(cell(tr(label), 150.));
        let option = |key: &'static str,
                      label: &'static str,
                      detail: &'static str,
                      checked: bool,
                      set: fn(&mut State, bool),
                      cx: &mut Context<Self>| {
            bar()
                .when(
                    key == "roformer" && (clean || (!cfg!(windows) && !cached)),
                    |row| row.opacity(0.55),
                )
                .child(
                    Checkbox::new(key)
                        .disabled(key == "roformer" && (clean || (!cfg!(windows) && !cached)))
                        .label(tr(label))
                        .checked(checked)
                        .on_change(cx.listener(move |this, value: &bool, _, cx| {
                            set(&mut this.speech, *value);
                            cx.notify()
                        })),
                )
                .child(div().flex_1())
                .child(div().text_color(muted).child(detail))
        };
        let panel = panel
            .when(!s.isolate_only && s.clip.is_none(), |panel| {
                panel.child(
                    segment()
                        .child(
                            ui_button("speech-new", cx)
                                .flex_1()
                                .label(tr("new_subtitles"))
                                .indicate(!s.align, cx)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.speech.align = false;
                                    cx.notify()
                                })),
                        )
                        .child(
                            ui_button("speech-sync", cx)
                                .flex_1()
                                .label(tr("align_existing_subtitles"))
                                .disabled(self.rows.is_empty() || (!self.loaded && !self.dirty))
                                .indicate(s.align, cx)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.speech.align = true;
                                    cx.notify()
                                })),
                        ),
                )
            })
            .child(
                bar().child(cell(tr("audio_track"), 150.)).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .child(self.speech_source_menu(cx)),
                ),
            )
            .when(
                s.isolate_only || (!s.align && !self.nav.mode.locked()),
                |p| {
                    let ms = self.streams.duration_ms;
                    let sample = Some((0, if ms == 0 { 300000 } else { ms.min(300000) }));
                    let selection = self.timeline.selection.filter(|(a, b)| b > a);
                    p.child(
                        field("range").child(
                            segment().children(
                                [
                                    ("speech-five", "first_5_min", sample),
                                    ("speech-full", "entire_audio", None),
                                    ("speech-selection", "selection", selection),
                                ]
                                .into_iter()
                                .map(|(id, label, range)| {
                                    let selected = if id == "speech-selection" {
                                        range.is_some() && range != sample && range == s.clip
                                    } else {
                                        range == s.clip
                                    };
                                    ui_button(id, cx)
                                        .label(tr(label))
                                        .indicate(selected, cx)
                                        .disabled(id == "speech-selection" && selection.is_none())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.change_speech_range(range);
                                            cx.notify()
                                        }))
                                }),
                            ),
                        ),
                    )
                },
            );
        if s.isolate_only {
            *height = 300.;
            return panel
                .child(div().text_color(muted).child(tr(if cached {
                    "the_saved_roformer_track_will_be_reused_without"
                } else {
                    "roformer_will_isolate_speech_from_background_audio_the"
                })))
                .when(!cached, |p| {
                    let ms = s
                        .clip
                        .map_or(self.streams.duration_ms, |(a, b)| b.saturating_sub(a));
                    let label = match s.separation_rate.filter(|_| ms > 0) {
                        Some(rate) => format!(
                            "{} ≈ {}",
                            tr("separation_time"),
                            roformer::estimate(rate, ms)
                        ),
                        None if ms == 0 => tr("unknown_recording_duration").to_owned(),
                        None => tr("an_estimate_will_be_available_after_the_first").to_owned(),
                    };
                    p.child(div().text_color(muted).child(label))
                })
                .child(
                    bar().justify_end().child(close.label(tr("cancel"))).child(
                        ui_button("isolate-start", cx)
                            .primary()
                            .label(tr(if cached {
                                "use_saved_track"
                            } else {
                                "start_2"
                            }))
                            .on_click(cx.listener(|this, _, w, cx| this.start_isolation(w, cx))),
                    ),
                );
        }
        let panel = panel
            .child(field("Model").child(div().flex_1().min_w_0().overflow_hidden().child(models)))
            .child(field("recording_language").child(if english {
                div().child(tr("english_en")).into_any_element()
            } else {
                LanguageSelect::new(&s.lang)
                    .flex_1()
                    .min_w_0()
                    .search_placeholder(tr("search_by_language_name_or_code"))
                    .into_any_element()
            }));
        let panel = panel
            .when(english, |p| {
                p.child(
                    div()
                        .text_color(muted)
                        .child(tr("this_en_model_only_recognizes_english")),
                )
            })
            .when(!s.align, |p| {
                p.child(
                    field("segmentation").child(
                        segment().children(
                            [(false, "subtitles_2"), (true, "voice_over")]
                                .into_iter()
                                .map(|(voice, label)| {
                                    ui_button(("speech-segmentation", voice as usize), cx)
                                        .label(tr(label))
                                        .indicate(self.prefs.voice_over == voice, cx)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.prefs.voice_over = voice;
                                            this.persist_settings(cx);
                                        }))
                                }),
                        ),
                    ),
                )
            });
        let panel = panel
            .child(section("audio_processing"))
            .child(option(
                "roformer",
                "isolate_vocals_slow_2",
                if cfg!(windows) {
                    "RoFormer · Vulkan"
                } else {
                    "RoFormer · Windows"
                },
                s.roformer,
                |s, on| s.roformer = on,
                cx,
            ))
            .when(clean || s.roformer, |p| {
                p.child(div().text_color(muted).child(tr(if clean {
                    "vocals_are_already_isolated_no_further_processing_is"
                } else if cached {
                    "the_saved_roformer_track_will_be_reused_without"
                } else {
                    "no_saved_track_found_roformer_will_isolate_vocals"
                })))
            })
            .when(s.roformer && !cached && !clean, |p| {
                let ms = s
                    .clip
                    .map_or(self.streams.duration_ms, |(a, b)| b.saturating_sub(a));
                let label = match s.separation_rate.filter(|_| ms > 0) {
                    Some(rate) => format!(
                        "{} ≈ {}",
                        tr("separation_time"),
                        roformer::estimate(rate, ms)
                    ),
                    None if ms == 0 => tr("unknown_recording_duration").to_owned(),
                    None => tr("an_estimate_will_be_available_after_the_first").to_owned(),
                };
                p.child(div().text_color(muted).child(label))
            })
            .child(option(
                "speech-vad",
                "skip_silence",
                "Silero VAD",
                s.vad,
                |s, on| s.vad = on,
                cx,
            ))
            .when(swedish, |p| {
                p.child(option(
                    "voxrex",
                    "refine_word_timings",
                    "VoxRex · FP32 · 1.26 GB",
                    s.voxrex,
                    |s, on| s.voxrex = on,
                    cx,
                ))
            });
        let panel = panel
            .child(section("speakers"))
            .child(option(
                "speech-diary",
                "identify_speakers_and_assign_actors",
                "pyannote",
                s.diarize(),
                |s, on| {
                    if s.clip.is_some() {
                        s.clip_diary = on
                    } else {
                        s.diary = on
                    }
                },
                cx,
            ))
            .when(reuse, |p| {
                p.child(option(
                    "speech-reuse",
                    "reuse_existing_diarization",
                    "",
                    s.reuse,
                    |s, on| s.reuse = on,
                    cx,
                ))
            })
            .when(needs_setup, |p| {
                p.child(div().text_color(muted).child(tr(
                    "no_hugging_face_token_found_open_diarization_setup",
                )))
            });
        let hint = if cfg!(windows) && lang == "auto" && !english {
            tr("to_use_voxrex_select_swedish_as_the_recording")
        } else if s.align {
            tr("keep_text_align_words_to_the_recording_and")
        } else {
            tr("create_subtitles_with_word_timings_review_before_applying")
        };
        let device = self.prefs.whisper_device;
        let backend = match device {
            Device::Auto if cfg!(windows) => "Whisper · Auto",
            _ => device.runtime(cfg!(windows)).1,
        };
        let advanced = ui_button("speech-advanced", cx)
            .px_0()
            .label(format!(
                "{} {}",
                if s.advanced { "⌄" } else { "›" },
                tr("advanced")
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.speech.advanced = !this.speech.advanced;
                cx.notify()
            }));
        let panel = panel
            .child(
                bar()
                    .child(advanced)
                    .child(div().flex_1())
                    .child(div().text_color(muted).child(backend)),
            )
            .when(s.advanced, |p| {
                p.when(cfg!(windows) && !s.isolate_only, |p| {
                    let mut choices = segment();
                    for (id, label, mode) in [
                        ("whisper-auto", "Auto", Device::Auto),
                        ("whisper-gpu", "GPU (Vulkan)", Device::Gpu),
                        ("whisper-cpu", "CPU", Device::Cpu),
                    ] {
                        choices = choices.child(ui_button(id, cx).label(label)
                            .indicate(device == mode, cx)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.prefs.whisper_device = mode;
                                this.persist_settings(cx);
                                cx.notify();
                            })));
                    }
                    p.child(field("device").child(choices))
                }).child(div().text_color(muted).child(hint))
                    .children(downloads.iter().map(|(label, n)| {
                        bar()
                            .child(label.clone())
                            .child(div().flex_1())
                            .child(file_size(*n))
                    }))
            });
        div()
            .id("speech-settings")
            .flex()
            .flex_col()
            .size_full()
            .child(div().flex_1().min_h_0().child(panel))
            .child(
                div()
                    .flex_none()
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        bar()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .whitespace_normal()
                                    .text_color(muted)
                                    .child(summary),
                            )
                            .child(close.label(tr("cancel")))
                            .child(
                                ui_button("speech-run", cx)
                                    .label(tr("start_2"))
                                    .primary()
                                    .disabled(self.dialog)
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.launch_speech(w, cx)),
                                    ),
                            ),
                    ),
            )
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use super::{Review, Undo, create_editor};
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Bounds, TestAppContext, WindowBounds, WindowOptions, px, size};
    #[gpui_kit::test]
    async fn review_srt_actors_and_undo_sync(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (handle, editor) = cx
            .update(|cx| {
                gpui_kit::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                            Default::default(),
                            size(px(1120.), px(760.)),
                        ))),
                        ..Default::default()
                    },
                    cx,
                    create_editor,
                )
            })
            .await
            .unwrap();
        cx.update_window(handle, |_, w, cx| {
            editor.update(cx, |e, cx| {
                e.audio = Some("test.mp4".into());
                cx.notify()
            });
            editor.update(cx, |e, cx| e.command("speech", w, cx));
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            w.click("speech-diary", cx);
            assert!(editor.read(cx).speech.diary);
            editor.update(cx, |e, cx| {
                e.speech.review = Some(Review {
                    reused: false,
                    lines: vec![(1000, 2200, "Hej".into())],
                    voices: Some((
                        vec![(990, 2210, "SPEAKER_00".into())],
                        Default::default(),
                        "CPU".into(),
                    )),
                });
                cx.notify()
            });
            w.render_frame(cx);
            w.click("speech-apply", cx);
            let e = editor.read(cx);
            assert!(e.ass.is_none() && e.dirty);
            assert!(!e.output().unwrap().contains("SPEAKER_00"));
            assert_eq!(e.rows[0].3.as_ref().unwrap().actor, "SPEAKER_00");
            assert_eq!(e.rows[0].2, "Hej");
            editor.update(cx, |e, cx| {
                e.speech.align = true;
                e.speech.review = Some(Review {
                    reused: false,
                    lines: vec![(900, 2100, "ignored".into())],
                    voices: None,
                });
                e.speech_apply(w, cx).unwrap();
                assert_eq!(e.rows[0].0, 900);
                assert_eq!(e.rows[0].2, "Hej");
                e.act(Undo, None, w, cx).unwrap();
                assert_eq!(e.rows[0].0, 1000);
            });
        })
        .unwrap();
    }
}
