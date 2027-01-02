#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod updates;
mod update_ui;
mod cleanup;
mod row_order;
mod startup_project;
mod commands;
mod controls;
use controls::{ToggleStyle, ui_button};
mod delivery;
mod hunspell;
mod i18n;
mod native_menu;
mod navigation;
mod project_actors;
mod reference_delay;
mod reference_menu;
mod reference_tools;
mod translation_memory;
mod memory_ui;
mod project_files;
mod spelling;
use gpui_kit::component::WindowExt;
use i18n::tr;
mod appearance;
mod cinema;
mod dialogue;
mod document;
mod frames;
mod js_editor;
mod js_engine;
mod js_syntax;
mod keys;
mod model_store;
mod movie_clip;
mod mpv;
mod native;
mod nf;
mod plugin_files;
mod plugin_params;
mod plugin_rules;
mod report_choices;
mod plugin_settings;
mod plugins;
mod preferences;
mod preferences_panel;
mod progress;
mod roformer;
mod runtime_paths;
mod save_picker;
mod scenes;
mod script_file;
mod search;
mod setup;
mod speakers;
mod speech;
mod whisper_device;
mod speech_clip;
mod speech_languages;
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
impl Editor {
    fn row_height(&self) -> f32 {
        30f32.max(self.prefs.sizes[1] as f32 + 8.)
    }
}
mod actor_picker;
mod actor_slots;
mod menus;
mod shell;
use gpui_kit::component::resizable::{resizable_panel, v_resizable};
use vss_dark::{ass::Ass, media, web};
mod columns;
mod editor_widths;
mod list_edit;
mod list_menu;
mod metrics;
mod pixel_width;
mod project;
mod split;
mod status_line;
mod subtitle_save;
mod themes;
mod timeline;
mod toolbar;
mod video;
mod voice_test;
mod wave_menu;
mod wave_mouse;
mod wave_track;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, Theme, ThemeMode,
    button::{Button, ButtonVariants},
    input::{Input, InputState, Textarea, TextareaState},
};
use gpui_kit::{prelude::*, *};
use rfd::AsyncFileDialog;
use srt::*;
use std::{
    fs,
    path::PathBuf,
    process::{Child, Command},
};
use vss_dark::{
    audio::{Channels, WaveFilter},
    peak_cache, srt,
};

#[derive(Clone, Copy)]
enum ActionKind {
    Open,
    Audio,
    Track(usize),
    Extract(usize),
    Channel(Channels),
    FilterWave(WaveFilter),
    Gain(i32),
    Save,
    ExportDocx,
    Edge(u64, bool),
    Shift(i8),
    Select(usize),
    Apply,
    RenameActor,
    Scenes,
    ToggleVideo,
    NewTranslation,
    ReferenceFile(usize),
    RemoveReference(usize),
    SetTimecode,
    Play,
    Follow,
    Add,
    Insert(usize, bool),
    Remove,
    Undo,
}
use ActionKind::*;

struct Editor {
    prefs: preferences::Prefs,
    setup: setup::State,
    token: Entity<InputState>,
    dialogue: Option<dialogue::Form>,
    cinema_focus: FocusHandle,
    jobs: [Option<progress::Job>; 3],
    speech: speech::State,
    voices: speakers::Voices,
    voice_name: Entity<InputState>,
    scenes: scenes::Scenes,
    hover_edge: bool,
    playhead: Option<u64>,
    clock_id: u64,
    project_request: u64,
    save_pending: bool,
    close_check: Option<Task<()>>,
    opening: Option<progress::Opening>,
    project_setup: bool,
    nav: navigation::State,
    redo: Vec<(usize, Vec<Cue>, Option<(Ass, String)>)>,
    caption: String,
    logo: std::sync::Arc<RenderImage>,
    tc: u64,
    tc_field: Entity<InputState>,
    loaded: bool,
    raw_times: Vec<(u64, u64)>,
    tm: memory_ui::Memory,
    references: [Option<project::Reference>; 2],
    selection: list_edit::Selection,
    video: video::Preview,
    movie_width: Option<Pixels>,
    editor_drag: Option<editor_widths::Drag>,
    movie_drag: bool,
    drag: Option<timeline::Drag>,

    list_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    rows: Vec<Cue>,
    index: usize,
    fields: [Entity<InputState>; 2],
    text: Entity<TextareaState>,
    reference_fields: [Entity<TextareaState>; 2],
    timing_hold: Option<(u64, usize)>,
    name: String,
    message: String,
    dirty: bool,
    dialog: bool,
    separated: Option<(usize, PathBuf)>,
    audio: Option<PathBuf>,
    media: Option<PathBuf>,
    streams: media::Streams,
    track: usize,
    actor: Entity<InputState>,
    actor_query: Entity<InputState>,
    actor_candidates: std::cell::RefCell<Vec<String>>,
    actor_slots: std::cell::RefCell<actor_slots::Slots>,
    editing: std::cell::Cell<bool>,
    original_actor: std::cell::RefCell<String>,
    last_actor: std::cell::RefCell<String>,
    ass: Option<Ass>,
    generation: u64,
    channels: Channels,
    filter: WaveFilter,
    loading: bool,
    gain: i32,
    timeline: timeline::Timeline,
    player: Option<Child>,
    history: Vec<(usize, Vec<Cue>)>,
}
impl Drop for Editor {
    fn drop(&mut self) {
        self.stop()
    }
}
impl Editor {
    fn stop(&mut self) {
        self.timing_hold = None;
        self.nav.resume = None;
        self.nav.range = None;
        self.clock_id += 1;
        self.playhead = None;
        self.video.cancel();
        self.video.edge = None;
        if let Some(p) = self.player.take() {
            video::terminate(p);
        }
    }
    fn pause(&mut self) {
        if let Some((a, b)) = self.nav.range
            && (self.video.playing || self.playhead.is_some() || self.player.is_some())
        {
            let at = self.playhead.unwrap_or(a).clamp(a, b - 1);
            self.stop();
            self.nav.resume = Some((at, b));
            self.video.edge = Some(at);
        }
    }
    fn fallback_clock(&mut self, a: u64, b: u64, w: &mut Window, cx: &mut Context<Self>) {
        let id = self.clock_id;
        let start = std::time::Instant::now();
        cx.spawn_in(w, async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(25))
                    .await;
                let active = cx.update(|w, cx| {
                    weak.update(cx, |this, cx| {
                        if this.clock_id != id {
                            return false;
                        }
                        let t = a + start.elapsed().as_millis() as u64
                            * this.nav.rate.unwrap_or(100)
                            / 100;
                        let alive = t < b
                            && (this.video.playing
                                || this
                                    .player
                                    .as_mut()
                                    .is_some_and(|p| matches!(p.try_wait(), Ok(None))));
                        this.playhead = alive.then_some(t);
                        if !alive && this.nav.repeat && t + 100 >= b {
                            this.nav.resume = this.nav.range;
                            this.run(Play, w, cx);
                        }
                        cx.notify();
                        alive
                    })
                });
                if !matches!(active, Ok(Ok(true))) {
                    break;
                }
            }
        })
        .detach();
    }
    fn line_counts(&self) -> impl IntoElement + use<> {
        let input = self.text.clone();
        let family = self.prefs.fonts[0].clone();
        let size = self.prefs.sizes[0];
        let mask = self.prefs.ignore;
        // Paint after the textarea so wrapped and scrolled rows use this frame's layout.
        canvas(
            |_, _, _| (),
            move |bounds, _, w, cx| {
                let state = input.read(cx);
                let Some(height) = state.line_height() else {
                    return;
                };
                let rows = metrics::line_counts(&state.value(), mask)
                    .enumerate()
                    .filter_map(|(i, count)| {
                        let top = state.row_bounds(i)?.top();
                        (top + height > bounds.top() && top < bounds.bottom())
                            .then_some((top, count))
                    })
                    .collect::<Vec<_>>();
                let mut style = w.text_style();
                style.font_family = family.into();
                style.font_weight = FontWeight::BOLD;
                style.color = cx.theme().foreground;
                for (top, count) in rows {
                    let text = count.to_string();
                    let run = style.to_run(text.len());
                    let line =
                        w.text_system()
                            .shape_line(text.into(), px(size as f32), &[run], None);
                    let origin = point(bounds.right() - px(6.) - line.width(), top);
                    let _ = line.paint(origin, height, TextAlign::Left, None, w, cx);
                }
            },
        )
        .size_full()
    }
    fn highlight_text(&self, cx: &mut Context<Self>) {
        use gpui_kit::component::input::TextDecoration;
        let text = self.text.read(cx).value();
        let decorations = appearance::highlights(&text, self.prefs.light)
            .into_iter()
            .map(|(range, style)| TextDecoration::new(range, style))
            .collect::<Vec<_>>();
        if self.text.read(cx).decorations() != decorations.as_slice() {
            self.text
                .update(cx, |field, cx| field.set_decorations(decorations, cx));
        }
    }
    fn subtitle_ext(&self) -> &'static str {
        if self.ass.is_some() {
            return "ass";
        }
        web::extension(std::path::Path::new(&self.name))
            .filter(|e| web::WEB.contains(e))
            .unwrap_or("srt")
    }
    // Read-only defaults for controls when there is no active subtitle.
    fn current(&self) -> &Cue {
        static EMPTY: Cue = Cue(0, 0, String::new(), None);
        self.rows.get(self.index).unwrap_or(&EMPTY)
    }
    fn order_cues(&mut self) {
        if row_order::by_start(&mut self.rows, |r| r.0, &mut self.index,
            &mut self.selection.rows, &mut self.raw_times) {
            self.tm.invalidate();
            self.nav.search.refresh.set(true);
            self.refresh_filter();
            self.scroll_row(self.index);
        }
    }
    fn load(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.order_cues();
        let Cue(a, b, t, event) = self.current();
        self.nav.search.refresh.set(true);
        self.editing.set(false);
        let name = event.as_ref().map(|e| e.actor.clone()).unwrap_or_default();
        self.original_actor.replace(name.clone());
        self.last_actor.replace(name);
        self.actor.update(cx, |field, cx| {
            field.set_value(
                event.as_ref().map(|e| e.actor.clone()).unwrap_or_default(),
                w,
                cx,
            )
        });
        for (f, v) in self
            .fields
            .iter()
            .zip([self.display_time(*a), self.display_time(*b)])
        {
            f.update(cx, |field, cx| field.set_value(v, w, cx))
        }
        self.text
            .update(cx, |field, cx| field.set_value(t.clone(), w, cx));
    }
    fn snap(&mut self) {
        if self.nav.mode.locked() || (!self.loaded && !self.dirty) || self.ass.is_some() {
            return;
        }
        if let Some(rate) = self.streams.fps {
            for cue in &mut self.rows {
                let times = rate.align(cue.0, cue.1);
                if times != (cue.0, cue.1) {
                    self.dirty = true;
                    (cue.0, cue.1) = times;
                }
            }
        }
    }
    fn begin_typing(&mut self) {
        if !self.editing.get() {
            self.checkpoint();
            self.editing.set(true);
        } else {
            self.video.invalidate();
        }
    }
    fn edit_actor(&mut self, name: String, explicit: bool, cx: &mut Context<Self>) {
        let previous = self.last_actor.borrow().clone();
        if (!explicit && previous == name)
            || self.rows.is_empty()
            || self.nav.mode.timing()
            || name.contains(['\n', '\r'])
            || (self.ass.is_some() && name.contains(','))
        {
            return;
        }
        self.last_actor.replace(name.clone());
        let targets = self.selection.targets(self.index);
        if !targets.iter().any(|&i| {
            self.rows
                .get(i)
                .is_some_and(|r| r.3.as_ref().map_or("", |e| e.actor.as_str()) != name)
        }) {
            return;
        }
        self.begin_typing();
        for i in targets {
            if let Some(row) = self.rows.get_mut(i) {
                let event = row.ensure_actor();
                event.voice = None;
                event.actor = name.clone();
            }
        }
        cx.notify();
    }
    fn checkpoint(&mut self) {
        if self.ass.is_some() || self.video.native.is_some() {
            self.stop();
            self.video.invalidate();
        }
        self.record_undo();
    }
    fn record_undo(&mut self) {
        self.tm.invalidate();
        self.timing_hold = None;
        self.nav.search.refresh.set(true);
        self.editing.set(false);
        self.redo.clear();
        self.raw_times.clear();
        if self.history.len() >= 30 {
            self.history.remove(0);
        }
        self.history.push((self.index, self.rows.clone()));
        self.dirty = true;
    }
    fn draft(&self, cx: &App) -> Result<Cue, String> {
        if self.rows.is_empty() {
            return Ok(self.current().clone());
        }
        let t = self.text.read(cx).value();
        let (a, b) = if self.nav.mode.locked() {
            (self.current().0, self.current().1)
        } else {
            let [a, b] = self.fields.each_ref().map(|f| f.read(cx).value());
            let a = self
                .read_display(&a, self.rows[self.index].0)
                .ok_or("Invalid start time")?;
            let b = self
                .read_display(&b, self.rows[self.index].1)
                .ok_or("Invalid end time")?;
            (a, b)
        };
        if b <= a {
            return Err("the_end_time_must_be_after_the_start".into());
        }
        if self.ass.is_none()
            && !t.trim().is_empty()
            && t.trim_end().lines().any(|l| l.trim().is_empty())
        {
            return Err("Remove empty lines within the subtitle.".into());
        }
        let mut active = self.rows[self.index].clone();
        let edit_actor = self.selection.contains(self.index, self.index)
            && self.actor.read(cx).value().to_string() != *self.last_actor.borrow();
        if edit_actor && self.ass.is_none() && !self.actor.read(cx).value().is_empty() {
            active.ensure_actor();
        }
        let mut event = active.3;
        if edit_actor && let Some(e) = &mut event {
            e.actor = self.actor.read(cx).value().to_string();
            if e.actor.contains(['\r', '\n']) || (self.ass.is_some() && e.actor.contains(',')) {
                return Err("actor_names_cannot_contain_commas_or_line_breaks".into());
            }
        }
        Ok(Cue(
            a,
            b,
            if self.ass.is_some() {
                t.to_string()
            } else {
                t.trim_end().to_string()
            },
            event,
        ))
    }
    fn act(
        &mut self,
        action: ActionKind,
        path: Option<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.rows.is_empty()
            && matches!(
                action,
                RenameActor | Remove | Select(_) | Apply | Shift(_) | Edge(_, _)
            )
        {
            return Ok(());
        }
        if self.nav.mode.locked()
            && matches!(action, Add | Insert(_, _) | Remove | Shift(_) | Edge(_, _))
        {
            return Ok(());
        }
        if self.nav.mode.timing() && matches!(action, RenameActor) {
            return Ok(());
        }
        if matches!(action, RenameActor) {
            let draft = self.draft(cx)?;
            let old = self.original_actor.borrow().clone();
            let new = self.actor.read(cx).value().trim().to_owned();
            if old.is_empty() || new.is_empty() || new == old {
                return Err(
                    "Select a row with an actor and enter a new name in the actor field.".into(),
                );
            }
            self.begin_typing();
            self.rows[self.index] = draft;
            let mut count = 0;
            for (i, c) in self.rows.iter_mut().enumerate() {
                if let Some(e) = &mut c.3
                    && (i == self.index || e.actor == old)
                {
                    e.voice = None;
                    e.actor = new.clone();
                    count += 1;
                }
            }
            self.actor_slots.borrow_mut().rename(&old, &new);
            self.message = format!("{old} → {new} • {} {count}", tr("changed"));
            self.load(w, cx);
            return Ok(());
        }
        if matches!(action, Scenes) {
            self.scene_action(cx);
            return Ok(());
        }
        if matches!(action, ToggleVideo) {
            self.video.hidden = !self.video.hidden;
            return Ok(());
        }
        if matches!(
            action,
            Select(_) | Follow | Shift(_) | Add | Insert(_, _) | Remove | Apply
        ) {
            self.video.edge = None;
        }
        if (self.video.playing || self.player.is_some() || self.nav.range.is_some())
            && matches!(
                action,
                Select(_) | Edge(_, _) | Shift(_) | Add | Insert(_, _) | Remove
            )
        {
            self.stop();
        }
        self.message.clear();
        if matches!(
            action,
            Follow | Select(_) | Undo | Add | Insert(_, _) | Remove | Shift(_)
        ) {
            self.timeline.selection = None;
            self.nav.resume = None;
            self.timeline.cursor = None;
            self.timeline.offset = None;
        }
        if matches!(action, Follow) {
            return Ok(());
        }
        if matches!(action, Undo) {
            self.tm.invalidate();
            self.stop();
            if self.draft(cx).as_ref().ok() != Some(self.current()) {
                self.load(w, cx);
                return Ok(());
            }
            if self
                .history
                .last()
                .is_some_and(|(_, rows)| !self.nav.mode.permits_history(&self.rows, rows))
            {
                return Err(tr("subtitle_times_are_locked").into());
            }
            if let Some((i, rows)) = self.history.pop() {
                let mut template = None;
                self.video.invalidate();
                if self.ass.is_some() && rows.first().is_some_and(|r| !r.is_ass()) {
                    template = self.ass.take().map(|doc| (doc, self.name.clone()));
                    self.name = PathBuf::from(&self.name)
                        .with_extension("srt")
                        .to_string_lossy()
                        .into_owned();
                }
                self.redo.push((
                    self.index,
                    std::mem::replace(&mut self.rows, rows),
                    template,
                ));
                self.selection = Default::default();
                self.index = i;
                self.dirty = true
            }
            self.load(w, cx);
            return Ok(());
        }
        if !self.rows.is_empty()
            && !matches!(
                action,
                Audio
                    | Open
                    | NewTranslation
                    | RemoveReference(_)
                    | FilterWave(_)
                    | Channel(_)
                    | Gain(_)
                    | Track(_)
                    | Extract(_)
            )
        {
            let cue = self.draft(cx)?;
            if self.rows[self.index] != cue {
                self.checkpoint();
                self.rows[self.index] = cue;
            }
        }
        let Cue(a, b, _, _) = *self.current();
        match action {
            SetTimecode => {
                self.set_tc(w, cx)?;
                self.project_setup = false;
                w.focus(&self.list_focus, cx);
                return Ok(());
            }
            NewTranslation => {
                if let Some(path) = path {
                    self.reference(0, path, true, w, cx)?;
                }
                return Ok(());
            }
            ReferenceFile(slot) => {
                if let Some(path) = path {
                    return self.reference(slot, path, false, w, cx);
                }
                return Ok(());
            }
            RemoveReference(slot) => {
                self.references[slot] = None;
                self.tm.invalidate();
                self.video.invalidate();
                cx.notify();
                return Ok(());
            }
            Open => {
                if let Some(path) = path {
                    let source = project_files::read_document(&path)?;
                    self.install(
                        &source,
                        path.extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("ass")),
                        path.file_name().unwrap().to_string_lossy().into_owned(),
                        w,
                        cx,
                    )?;
                    self.prefs.document(Some(path));
                    return Ok(());
                }
            }
            ExportDocx => {
                if let Some(path) = path {
                    self.export_dialogue(path, cx)?;
                }
                return Ok(());
            }
            Save => {
                if self.save_pending {
                    return Err(tr("drive.wait").into());
                }
                if let Some(path) = path {
                    self.start_subtitle_save(path, w, cx)?;
                }
            }
            Gain(delta) => {
                self.gain = (self.gain + delta).clamp(25, 800);
                return Ok(());
            }
            Audio => {
                if let Some(path) = path {
                    self.open_media(path, w, cx)
                }
                return Ok(());
            }
            FilterWave(f) => {
                if self.audio.is_none() {
                    self.filter = f;
                } else if self.filter != f {
                    self.analyze(self.track, self.channels, f, cx);
                }
                return Ok(());
            }
            Channel(mode) => {
                if self.audio.is_none() && self.streams.audio.len() > 1 {
                    self.channels = mode;
                    self.message = "select_an_audio_track".into();
                    return Ok(());
                }
                self.analyze(self.track, mode, self.filter, cx);
                return Ok(());
            }
            Track(i) => {
                self.analyze_source(i, self.channels, self.filter, None, cx);
                return Ok(());
            }
            Extract(i) => {
                self.extract(i, w, cx);
                return Ok(());
            }
            Play => {
                if self.prefs.on_play {
                    self.scheduled_save(cx)?;
                }
                let end = std::mem::take(&mut self.nav.until_end);
                let total = self
                    .streams
                    .duration_ms
                    .max(self.timeline.duration())
                    .max(b);
                let range = wave_mouse::play_range(
                    (a, b),
                    self.timeline.cursor,
                    self.timeline.selection,
                    total,
                    end,
                    self.nav.repeat,
                );
                let (a, b) = if end {
                    range
                } else {
                    self.nav.resume.take().unwrap_or(range)
                };
                self.stop();
                self.nav.range = Some((a, b));
                if self.video.native.is_some() {
                    if self.audio.is_none() && !self.streams.audio.is_empty() {
                        return Err("select_an_audio_track".into());
                    }
                    self.native_seek(a, Some(b));
                    return Ok(());
                }
                if self.streams.video && !self.video.hidden {
                    if self.audio.is_none() && !self.streams.audio.is_empty() {
                        return Err("select_an_audio_track".into());
                    }
                    self.preview_at(a, Some(b - a), w, cx);
                    if self.streams.audio.is_empty() {
                        self.fallback_clock(a, b, w, cx);
                        return Ok(());
                    }
                }
                let path = self.audio.as_ref().ok_or("open_a_media_file_first")?;
                let path = path.clone();
                let token = self.clock_id;
                let speed = self.nav.rate.unwrap_or(100);
                let track = self.audio_index();
                let task = cx.background_executor().spawn(async move {
                    vss_dark::audio::command("ffplay")
                        .args([
                            "-nodisp",
                            "-af",
                            &format!("atempo={}", speed as f64 / 100.),
                            "-ast",
                            &format!("a:{}", track),
                            "-autoexit",
                            "-loglevel",
                            "error",
                            "-ss",
                            &format!("{}ms", a),
                            "-t",
                            &format!("{}ms", b - a),
                            "-i",
                        ])
                        .arg(path)
                        .spawn()
                });
                cx.spawn_in(w, async move |weak, cx| {
                    let mut result = Some(task.await);
                    let _ = cx.update(|w, cx| {
                        weak.update(cx, |this, cx| {
                            if this.clock_id != token {
                                return;
                            }
                            match result.take().unwrap() {
                                Ok(p) => {
                                    this.player = Some(p);
                                    this.fallback_clock(a, b, w, cx);
                                }
                                Err(e) => {
                                    this.stop();
                                    this.message = format!("ffplay • {e}");
                                    cx.notify();
                                }
                            }
                        })
                    });
                    if let Some(Ok(p)) = result {
                        video::terminate(p);
                    }
                })
                .detach();
            }
            Follow => {}
            Select(i) => self.index = i,
            Edge(ms, end) => {
                let ms = if self.ass.is_none()
                    && let Some(fps) = self.streams.fps
                {
                    fps.align(ms, ms + 1).0
                } else {
                    ms
                };
                if (end && ms <= a) || (!end && ms >= b) || ms >= 36000000000 {
                    return Err("the_end_time_must_be_after_the_start".into());
                }
                self.checkpoint();
                if self.timeline.selection == Some((a, b)) {
                    self.timeline.selection = Some(if end { (a, ms) } else { (ms, b) });
                }
                self.timeline.cursor = Some(ms);
                self.video.edge = Some(if end {
                    ms.saturating_sub(
                        self.streams
                            .fps
                            .map(|r| (1000. / r.value()).round() as u64)
                            .unwrap_or(40),
                    )
                    .max(a)
                } else {
                    ms
                });
                if end {
                    self.rows[self.index].1 = ms
                } else {
                    self.rows[self.index].0 = ms
                }
            }
            Shift(delta) => {
                let rate = self
                    .streams
                    .fps
                    .ok_or(tr("open_a_video_with_a_known_frame_rate"))?;
                let (start, end) = rate.shift_frames(a, b, delta).ok_or("Time out of range")?;
                if (start, end) != (a, b) {
                    self.checkpoint();
                    self.rows[self.index].0 = start;
                    self.rows[self.index].1 = end;
                }
            }
            Add | Insert(_, _) => {
                let (row, before) = match action {
                    Insert(i, before) => (i, before),
                    _ => (self.index, false),
                };
                let mut event = if self.rows.is_empty() {
                    self.ass.as_ref().map(Ass::blank_event)
                } else {
                    self.rows.get(row).ok_or("Subtitle not found")?.3.clone()
                };
                if let Some(e) = &mut event {
                    e.scene = false;
                }
                let index = if self.rows.is_empty() {
                    0
                } else if before {
                    row
                } else {
                    row + 1
                };
                let fps = if self.ass.is_none() {
                    self.streams.fps
                } else {
                    None
                };
                let track = wave_track::Track(self.nav.search.delivery);
                let (previous, next) = track.insertion_bounds(&self.rows, index);
                let (start, end) = media::insertion_span(
                    previous,
                    next,
                    35_999_999_999 - self.tc,
                    self.prefs.rules.gap_ms(self.streams.fps.map(|r| r.ratio())),
                    self.prefs.rules.duration,
                    before && !self.rows.is_empty(),
                    fps,
                )
                .ok_or("not_enough_space_for_a_subtitle_move_the")?;
                if self.ass.is_some() && end - start < 10 {
                    return Err("not_enough_space_for_a_subtitle_move_the".into());
                }
                self.checkpoint();
                let cue = Cue(start, end, self.prefs.rules.text.clone(), event);
                self.index = track.insert(&mut self.rows, index, cue);
                self.refresh_filter();
            }
            Remove => {
                if !wave_track::Track(self.nav.search.delivery).shows(self.current()) {
                    return Ok(());
                }
                self.selection = Default::default();
                self.checkpoint();
                self.rows.remove(self.index);
                self.focus_after_delete(self.index);
            }
            Apply => self.message = "changes_applied".into(),
            Undo | ToggleVideo | RenameActor | Scenes => unreachable!(),
        }
        if matches!(
            action,
            Apply | Shift(_) | Add | Insert(_, _) | Edge(_, _) | Select(_)
        ) {
            self.snap();
        }
        self.load(w, cx);
        Ok(())
    }
    fn start_subtitle_save(
        &mut self,
        mut path: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.order_cues();
        let inferred = path.extension().is_none();
        let ext = self.subtitle_ext();
        if inferred {
            path.set_extension(ext);
        }
        let target = web::extension(&path).ok_or_else(|| format!("Save as .{ext}"))?;
        if (target != "ass" && self.ass.is_some()) || (target == "srt" && ext != "srt") {
            return Err(format!("Save as .{ext}"));
        }
        let references = self
            .references
            .iter()
            .flatten()
            .map(|r| r.path.clone())
            .collect::<Vec<_>>();
        if references.contains(&path) {
            return Err(subtitle_save::REFERENCE.into());
        }
        self.snap();
        let mut conversion = None;
        let data = if target == "ass" && self.ass.is_none() {
            let (doc, _) = Ass::parse(include_str!("../speakers/default.ass"))?;
            let mut disk = self.rows.clone();
            doc.adopt(&mut disk);
            project::shift(&mut disk, self.tc, 0)?;
            let data = with_bom(&doc.encode(&disk));
            conversion = Some(doc);
            data
        } else {
            self.output_as(target)?
        };
        let saved = self.rows.clone();
        let session = self.prefs.session;
        let tc = self.tc;
        let backup = self.prefs.backup;
        let file = path.clone();
        let project_write = if !self.nav.legacy && let Some(project) = self.nav.project.clone() {
            let mut rows = saved.clone();
            if let Some(doc) = &conversion {
                doc.adopt(&mut rows);
            }
            Some(self.project_writer(project, path.clone(), rows)?)
        } else {
            None
        };
        let task = cx.background_executor().spawn(async move {
            subtitle_save::save(&file, &data, backup, inferred, &references)?;
            if let Some(write) = project_write {
                write().map_err(|error| format!("{} • {}: {error}", tr("subtitles_saved"), tr("save_failed")))?;
            }
            Ok::<(), String>(())
        });
        self.save_pending = true;
        self.message = tr("drive.wait").into();
        cx.spawn_in(w, async move |weak, cx| {
            let result = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.save_pending = false;
                    cx.notify();
                    if session != this.prefs.session {
                        return;
                    }
                    if let Err(error) = result {
                        this.message = i18n::translate(&error).to_owned();
                        if saved.is_empty() || this.nav.project.is_some() {
                            this.dirty = true;
                            let reason = this.message.clone();
                            w.open_alert_dialog(cx, move |alert, _, cx| {
                                alert
                                    .centered()
                                    .title(commands::centered(tr("save_failed")))
                                    .description(commands::centered(reason.clone()))
                                    .footer(commands::footer("OK", None, cx))
                            });
                        }
                        return;
                    }
                    // A slow destination must not replace a newer draft or clear its dirty flag.
                    if tc != this.tc
                        || saved != this.rows
                        || this.draft(cx).as_ref().ok() != Some(this.current())
                    {
                        this.dirty = true;
                        this.message =
                            format!("{} • {}", tr("subtitles_saved"), tr("unsaved_changes"));
                        return;
                    }
                    if let Some(doc) = conversion {
                        for (_, old) in &mut this.history {
                            doc.adopt(old);
                        }
                        for (_, old, template) in &mut this.redo {
                            if template.is_none() {
                                doc.adopt(old);
                            }
                        }
                        doc.adopt(&mut this.rows);
                        this.ass = Some(doc);
                        this.video.invalidate();
                        this.load(w, cx);
                    }
                    if let Err(error) = this.subtitle_saved(path, target, w, cx) {
                        this.dirty = true;
                        this.message = error;
                    }
                })
            });
        })
        .detach();
        Ok(())
    }
    fn subtitle_saved(
        &mut self,
        path: PathBuf,
        target: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.prefs.document(Some(path.clone()));
        self.raw_times.clear();
        self.loaded = true;
        self.name = path.file_name().unwrap().to_string_lossy().into_owned();
        self.message = tr("subtitles_saved").into();
        if !self.nav.legacy && self.nav.project.is_some() {
            self.message = tr("project_saved").into();
        } else if (self.nav.legacy && target == "ass")
            || self.rows.iter().any(|r| r.delivery() != Delivery::Regular)
            || target == "srt"
                && self
                    .rows
                    .iter()
                    .any(|r| r.3.as_ref().is_some_and(|e| !e.actor.trim().is_empty()))
        {
            // SRT is saved, but the actor assignments still need a project.
            self.dirty = true;
            self.message = tr(
                if self.nav.legacy {
                    "save_a_copy_in_visualsubsync_rs_format"
                } else if self.rows.iter().any(|r| r.delivery() != Delivery::Regular) {
                    "fn.save"
                } else {
                    "srt_saved_save_the_project_to_keep_actor"
                },
            )
            .into();
            let name = path.with_extension(if self.nav.legacy {
                "rs.vssprj"
            } else {
                "vssprj"
            });
            let saved = self.rows.clone();
            self.pick_output(
                name,
                vec![("VisualSubSync", vec!["vssprj"])],
                w,
                cx,
                move |this, file, _, cx| {
                    if this.prefs.source.as_ref() != Some(&path)
                        || this.rows != saved
                        || this.draft(cx).as_ref().ok() != Some(this.current())
                    {
                        return;
                    }
                    match this.write_project(file, cx) {
                        Ok(()) => this.dirty = false,
                        Err(e) => this.message = e,
                    }
                    cx.notify();
                },
            );
            return Ok(());
        }
        self.dirty = false;
        Ok(())
    }
    fn analyze(
        &mut self,
        track: usize,
        mode: Channels,
        filter: WaveFilter,
        cx: &mut Context<Self>,
    ) {
        let clean = self
            .external_audio()
            .cloned()
            .filter(|_| track == self.track && mode == Channels::All);
        self.analyze_source(track, mode, filter, clean, cx)
    }
    fn external_audio(&self) -> Option<&PathBuf> {
        self.audio
            .as_ref()
            .filter(|p| self.media.as_ref().is_some_and(|file| file != *p))
    }
    fn audio_index(&self) -> usize {
        if self.external_audio().is_some() {
            0
        } else {
            self.track
        }
    }
    fn analyze_source(
        &mut self,
        track: usize,
        mode: Channels,
        filter: WaveFilter,
        clean: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let mode = if clean.is_some() || self.streams.audio.get(track).is_some_and(|t| !t.center) {
            Channels::All
        } else {
            mode
        };
        if self.media.is_none() {
            self.channels = mode;
            return;
        }
        let index = if clean.is_some() { 0 } else { track };
        let is_clean = clean.is_some();
        let Some(path) = clean.or_else(|| self.media.clone()) else {
            return;
        };
        self.loading = true;
        self.generation += 1;
        let generation = self.generation;
        self.message.clear();
        let pos = self.begin(progress::AUDIO, cx);
        let task = cx.background_executor().spawn(async move {
            (
                peak_cache::load_progress(&path, mode, index, filter, &pos),
                if is_clean {
                    Some(path.clone())
                } else {
                    roformer::restore(&path, track)
                },
                path,
            )
        });
        cx.spawn(async move |weak, cx| {
            let (result, cached, path) = task.await;
            let _ = weak.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(peaks) => {
                        this.stop();
                        // Opening media clears the old timeline before the asynchronous probe.
                        // A project may already have restored its viewport by the time peaks arrive.
                        if this.track != track || this.channels != mode {
                            this.reset_voices();
                        }
                        this.nav.requested_track = None;
                        this.track = track;
                        this.channels = mode;
                        this.filter = filter;
                        this.timeline = timeline::Timeline {
                            normalization: vss_dark::audio::display_scale(&peaks, filter),
                            summary: vss_dark::audio::overview(&peaks).into(),
                            samples: peaks.into(),
                            zoom: this.timeline.zoom,
                            selection: None,
                            cursor: this.timeline.cursor,
                            narrator_footer: this.timeline.narrator_footer,
                            offset: this.timeline.offset,
                        };
                        this.separated = cached.map(|file| (track, file));
                        this.audio = Some(path);
                        this.finish_job(progress::AUDIO, tr("waveform_ready"));
                    }
                    Err(e) => this.finish_job(progress::AUDIO, &e),
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn run(&mut self, a: ActionKind, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog {
            return;
        }
        if matches!(a, Extract(_)) {
            self.discard(w, cx, move |this, w, cx| this.confirmed(a, w, cx));
        } else {
            self.confirmed(a, w, cx)
        }
    }
    fn confirmed(&mut self, a: ActionKind, w: &mut Window, cx: &mut Context<Self>) {
        if matches!(a, Save | ExportDocx) {
            let mut name = PathBuf::from(&self.name);
            let mut filters = Vec::new();
            if matches!(a, ExportDocx) {
                name.set_extension("docx");
                filters.push((tr("narrator_dialogue_list"), vec!["docx"]));
            } else {
                let ext = self.subtitle_ext();
                filters.push((tr("subtitles_2"), vec![ext]));
                if ext != "ass" {
                    filters.extend([
                        ("ASS", vec!["ass"]),
                        ("WebVTT", vec!["vtt", "webvtt"]),
                        ("TTML", vec!["ttml", "xml"]),
                        ("IMSC", vec!["imsc"]),
                        ("DFXP", vec!["dfxp"]),
                    ]);
                }
            }
            self.pick_output(name, filters, w, cx, move |this, path, w, cx| {
                this.finish(a, Some(path), w, cx)
            });
            return;
        }
        if matches!(a, Open | Audio | ReferenceFile(_) | NewTranslation) {
            self.pick_input(a, None, w, cx);
            return;
        }
        self.finish(a, None, w, cx)
    }
    fn pick_input(
        &mut self,
        a: ActionKind,
        encoding: Option<&'static encoding_rs::Encoding>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dialog = true;
        cx.notify();
        let draft = self.draft(cx);
        let picker = AsyncFileDialog::new().set_parent(w);
        // Return to GPUI before waiting for a native modal dialog.
        cx.spawn_in(w, async move |weak, cx| {
            let result = {
                match a {
                    Audio => {
                        picker
                            .add_filter(
                                tr("media.filter"),
                                &[
                                    "wav", "rf64", "flac", "mp3", "aac", "m4a", "ogg", "opus",
                                    "mp4", "mkv", "mov", "avi", "webm", "m2ts", "ts",
                                ],
                            )
                            .pick_file()
                            .await
                    }
                    _ => {
                        picker
                            .add_filter(tr("subtitles_2"), web::ALL)
                            .pick_file()
                            .await
                    }
                }
            };
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.dialog = false;
                    cx.notify();
                    if let Some(file) = result {
                        if matches!(a, Open | NewTranslation) && this.draft(cx) != draft {
                            this.message = "the_text_changed_while_you_were_choosing_a".into();
                            cx.notify();
                            return;
                        }
                        if matches!(a, Audio) {
                            this.finish(a, Some(file.path().to_owned()), w, cx)
                        } else {
                            this.read_subtitles(file.path().to_owned(), a, encoding, w, cx)
                        }
                    }
                })
            });
        })
        .detach();
    }
    fn read_subtitles(
        &mut self,
        path: PathBuf,
        action: ActionKind,
        encoding: Option<&'static encoding_rs::Encoding>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.project_request += 1;
        let request = self.project_request;
        let read_id = progress::ReadId::Subtitles(request);
        self.begin_read(read_id, &path, progress::ReadOp::Subtitles(action, encoding), cx);
        let session = self.prefs.session;
        let task = cx.background_executor().spawn(async move {
            let result = project_files::read_with_encoding(&path, encoding);
            (path, result)
        });
        cx.spawn_in(w, async move |weak, cx| {
            let (path, result) = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.end_read(read_id, cx);
                    if this.project_request != request || session != this.prefs.session {
                        return;
                    }
                    let source = match result {
                        Ok(source) => source,
                        Err(e) => {
                            this.message = e;
                            cx.notify();
                            return;
                        }
                    };
                    let install = move |this: &mut Self, w: &mut Window, cx: &mut Context<Self>| {
                        if this.project_request != request || session != this.prefs.session {
                            return;
                        }
                        let result = match action {
                            Open => this
                                .install(
                                    &source,
                                    path.extension()
                                        .is_some_and(|ext| ext.eq_ignore_ascii_case("ass")),
                                    path.file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .into_owned(),
                                    w,
                                    cx,
                                )
                                .map(|_| {
                                    this.prefs.document(Some(path.clone()));
                                    this.scroll_row(this.index)
                                }),
                            ReferenceFile(slot) => {
                                this.install_reference(slot, path.clone(), false, &source, w, cx)
                            }
                            NewTranslation => {
                                this.install_reference(0, path.clone(), true, &source, w, cx)
                            }
                            _ => unreachable!(),
                        };
                        if let Err(e) = result {
                            this.message = e
                        }
                        cx.notify()
                    };
                    if matches!(action, ReferenceFile(_)) {
                        install(this, w, cx)
                    } else {
                        this.discard(w, cx, install)
                    }
                })
            });
        })
        .detach();
    }
    fn finish(
        &mut self,
        a: ActionKind,
        path: Option<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(a, Select(_) | Insert(_, _) | Add | Undo | Remove) {
            self.selection = Default::default();
        }
        let saving_empty = matches!(a, Save) && self.rows.is_empty() && path.is_some();
        if let Err(e) = self.act(a, path, w, cx) {
            if saving_empty {
                let reason = e.clone();
                w.open_alert_dialog(cx, move |alert, _, cx| {
                    alert
                        .centered()
                        .title(commands::centered(tr("save_failed")))
                        .description(commands::centered(reason.clone()))
                        .footer(commands::footer("OK", None, cx))
                });
            }
            self.message = e
        }
        if !self.rows.is_empty()
            && matches!(a, Add | Insert(_, _) | Open | Undo | Remove | Select(_))
        {
            self.scroll_row(self.index);
        }
        cx.notify()
    }
    fn center_unavailable(&self) -> Option<&'static str> {
        if self.loading {
            return Some("analyzing_audio");
        }
        if self.media.is_none() {
            return None;
        }
        if self.audio.is_none() {
            return Some("select_an_audio_track");
        }
        if self.external_audio().is_some() {
            return Some("no_center_channel_roformer");
        }
        match self.streams.audio.get(self.track) {
            Some(track) if track.center => None,
            Some(track) if track.channels == Some(2) => Some("no_center_channel_2_0_audio"),
            _ => Some("no_center_channel_on_this_track"),
        }
    }
    fn button(&self, label: &'static str, action: ActionKind, cx: &mut Context<Self>) -> Button {
        let disabled = self.dialog
            || match action {
                Channel(Channels::Center) => self.center_unavailable().is_some(),
                Audio | Channel(_) => self.loading,
                Gain(delta) => {
                    if delta > 0 {
                        self.gain >= 800
                    } else {
                        self.gain <= 25
                    }
                }
                RenameActor => self.nav.mode.timing() || self.rows.is_empty(),
                Remove => self.rows.is_empty() || self.nav.mode.locked(),
                Add | Insert(_, _) | Shift(_) | Edge(_, _) => self.nav.mode.locked(),
                Play => {
                    self.audio.is_none()
                        && !(self.streams.video
                            && self.streams.audio.is_empty()
                            && !self.video.hidden)
                }
                _ => false,
            };
        let symbol = match action {
            ToggleVideo => {
                if self.video.hidden {
                    "▻"
                } else {
                    "⊟"
                }
            }
            Follow => "◎",
            Gain(v) => {
                if v > 0 {
                    "↕+"
                } else {
                    "↕−"
                }
            }
            Shift(v) => {
                if v > 0 {
                    "+5fs"
                } else {
                    "100←"
                }
            }
            _ => label,
        };
        let btn = match action {
            Channel(c) => ui_button(label, cx).indicate(c == self.channels && !disabled, cx),
            _ => ui_button(label, cx),
        }
        .label(tr(symbol))
        .tooltip(tr(label))
        .disabled(disabled);
        let btn = match action {
            ToggleVideo => btn.tooltip(format!("{}  {}", tr(label), self.hint("video"))),
            Save => btn.indicate(true, cx),
            Remove => btn.border_color(cx.theme().danger),
            Undo => btn.icon(IconName::Undo),
            Shift(_) => btn.tooltip(format!("{} {label}", tr("shift_the_current_subtitle_by"))),
            Play => btn.icon(IconName::Play).tooltip(format!(
                "{} {}",
                tr("play_the_current_subtitle"),
                self.hint("play")
            )),
            Follow => btn.tooltip(tr("center_the_waveform_on_the_current_subtitle")),
            Add => btn.icon(IconName::Plus),
            _ => btn,
        };
        btn.on_click(cx.listener(move |this, _, w, cx| this.run(action, w, cx)))
    }
}
fn bar() -> Div {
    div().flex().items_center().gap_2().flex_none()
}
fn with_bom(s: &str) -> String {
    format!("\u{feff}{}", s.trim_start_matches('\u{feff}'))
}
fn cell(text: impl Into<SharedString>, width: f32) -> Div {
    div().w(px(width)).flex_none().child(text.into())
}
impl Editor {
    fn resize_editor(&mut self, x: Pixels, finish: bool, w: &Window, cx: &mut Context<Self>) {
        if let Some(drag) = self.editor_drag {
            let width = f32::from(w.viewport_size().width) - 16. - 8. * (drag.layout + 1) as f32;
            self.prefs.editor_widths[drag.layout] = drag.moved(f32::from(x), width);
            if finish {
                self.editor_drag = None;
                self.persist_settings(cx);
            } else {
                cx.notify();
            }
        }
    }
}
impl Render for Editor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_filter();
        if self.playhead.is_none() || !self.nav.mode.timing() || !w.is_window_active() {
            self.timing_hold = None;
        }
        if self.prefs.cinema && self.video.native.is_some() {
            return self.cinema(cx).into_any_element();
        }
        if self.prefs.cinema {
            self.leave_cinema(w, cx);
        }
        if !self.message.is_empty() && self.nav.messages.last() != Some(&self.message) {
            if self.nav.messages.len() == 100 {
                self.nav.messages.remove(0);
            }
            self.nav.messages.push(self.message.clone());
        }
        self.nav.alert = w.has_active_dialog(cx);
        if cfg!(target_os = "macos") {
            self.sync_native_menu(w, cx);
        }
        self.update_memory(cx);
        self.refresh_preview(w, cx);
        // set_value resets selection and scroll. Leave both intact across playback repaints.
        for (slot, field) in self.reference_fields.iter().enumerate() {
            let value = self.reference_text(slot, self.index);
            if field.read(cx).value().as_ref() != value.as_str() {
                field.update(cx, |f, cx| f.set_value(value, w, cx));
            }
        }
        let list_pane = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(self.table(w, cx))
            .children(self.opening_overlay(cx));
        let Cue(a, b, _, _) = *self.current();
        if let Some(head) = self.playhead
            && self.drag.is_none()
        {
            let (start, span) = self.view_range(a, b);
            let total = self.timeline.duration().max(self.streams.duration_ms);
            if let Some(next) = wave_mouse::follow(start, span, total, head) {
                self.timeline.offset = Some(next);
                self.timeline.zoom = Some(span);
            }
        }
        let (start, span) = self.view_range(a, b);
        let mut audio = self
            .media
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("choose_an_audio_or_video_file").into());
        if let Some(rate) = self.streams.fps {
            audio = format!("{:.3} fps · {audio}", rate.value());
        }
        let audio_pane = div()
            .flex()
            .flex_col()
            .id("audio-pane")
            .test_support()
            .size_full()
            .overflow_hidden()
            .px_2()
            .pt_1()
            .child(
                bar()
                    .id("upper-wave-toolbar")
                    .w_full()
                    .overflow_x_scroll()
                    .pb_1()
                    .gap_1()
                    .justify_between()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.transport(true, span, w, cx))
                    .child(div().flex_1().min_w_0().text_right().truncate().child(
                        if self.loading {
                            tr("analyzing_audio").to_string()
                        } else {
                            audio
                        },
                    )),
            )
            .child(div().flex_1().min_h_0().child({
                let wave = div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .min_w_0()
                    .child(self.strip(false, cx))
                    .child(
                        bar()
                            .w_full()
                            .justify_between()
                            .text_xs()
                            .bg(rgb(0x282f39))
                            .text_color(rgb(0xe0e8f2))
                            .children((0..=6).map(|i| self.display_time(start + i * span / 6))),
                    );
                if self.streams.video && !self.video.hidden {
                    div()
                        .flex()
                        .size_full()
                        .child(wave.flex_1())
                        .child(
                            div()
                                .id("movie-split")
                                .test_support()
                                .w(px(7.))
                                .h_full()
                                .flex_none()
                                .cursor(CursorStyle::ResizeLeftRight)
                                .hover(|d| d.bg(rgb(0x397d82)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, e: &MouseDownEvent, _, cx| {
                                        this.movie_drag = e.click_count == 1;
                                        if !this.movie_drag {
                                            this.movie_width = None;
                                            cx.notify()
                                        }
                                    }),
                                ),
                        )
                        .child(self.picture())
                        .into_any_element()
                } else {
                    wave.into_any_element()
                }
            }))
            .when(self.audio.is_some(), |d| {
                d.child(
                    bar()
                        .pt_1()
                        .bg(rgb(0x090c10))
                        .text_color(rgb(0xe0e8f2))
                        .child(div().flex_1().child(self.strip(true, cx)))
                        .child(self.display_time(self.timeline.duration())),
                )
            })
            .child(
                div()
                    .id("wave-toolbar")
                    .test_support()
                    .flex_none()
                    .h(px(38.))
                    .w_full()
                    .overflow_x_scroll()
                    .child(self.transport(false, span, w, cx)),
            );
        let refs = self.references.iter().flatten().count();
        let layout = refs.saturating_sub(1);
        let widths = if refs == 0 {
            [1., 0., 0.]
        } else {
            self.prefs.editor_widths[layout]
        };
        let text_pane = div()
            .flex()
            .flex_col()
            .id("text-pane")
            .test_support()
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().secondary)
            .px_2()
            .py_1()
            .child(
                bar()
                    .pb_1()
                    .child(
                        div()
                            .flex()
                            .w(relative(widths[0]))
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .child(format!(
                                "{} {} / {}",
                                tr("subtitle_3"),
                                (self.index + 1).min(self.rows.len()),
                                self.rows.len()
                            ))
                            .child(self.actor_picker(w, cx))
                            .child(self.button("rename_all", RenameActor, cx))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_right()
                                    .truncate()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(
                                        "{:.3} s   /   {} {}",
                                        (b - a) as f64 / 1000.,
                                        metrics::count(
                                            &self.text.read(cx).value(),
                                            self.prefs.ignore
                                        ),
                                        tr("characters")
                                    )),
                            ),
                    )
                    .children(
                        (0..2)
                            .filter(|&j| self.references[j].is_some())
                            .enumerate()
                            .map(|(i, slot)| {
                                div().w(relative(widths[i + 1])).min_w_0()
                                    .child(self.reference_controls(slot, cx))
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .w(relative(widths[0]))
                            .min_w_0()
                            .relative()
                            .pl(px(if self.prefs.line_counts { 42. } else { 0. }))
                            .child(
                                Textarea::new(&self.text)
                                    .accessibility_id("subtitle-editor")
                                    .bordered(false)
                                    .font_family(self.prefs.fonts[0].clone())
                                    .text_size(px(self.prefs.sizes[0] as f32))
                                    .line_height(px(self.prefs.sizes[0] as f32 * 1.35))
                                    .disabled(self.nav.mode.timing() || self.rows.is_empty())
                                    .aria_label(tr("subtitle.text"))
                                    .h(relative(1.)),
                            )
                            .when(self.prefs.line_counts, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top_0()
                                        .bottom_0()
                                        .w(px(40.))
                                        .overflow_hidden()
                                        .border_r_1()
                                        .border_color(cx.theme().border)
                                        .child(self.line_counts()),
                                )
                            }),
                    )
                    .children(
                        (0..2)
                            .filter(|&j| self.references[j].is_some())
                            .enumerate()
                            .flat_map(|(i, j)| {
                                let grip = div()
                                    .id(("editor-split", i))
                                    .test_support()
                                    .w(px(8.))
                                    .h_full()
                                    .flex_none()
                                    .cursor(CursorStyle::ResizeLeftRight)
                                    .hover(|d| d.bg(rgb(0x397d82)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                            if e.click_count == 2 {
                                                this.editor_drag = None;
                                                this.prefs.editor_widths[layout] =
                                                    editor_widths::EQUAL[layout];
                                                this.persist_settings(cx);
                                            } else {
                                                this.editor_drag = Some(editor_widths::Drag {
                                                    layout,
                                                    left: i,
                                                    start: f32::from(e.position.x),
                                                    original: widths,
                                                });
                                            }
                                        }),
                                    );
                                let pane = div()
                                    .id(("ref-pane", j))
                                    .w(relative(widths[i + 1]))
                                    .min_w_0()
                                    .min_h_0()
                                    .child(
                                        Textarea::new(&self.reference_fields[j])
                                            .accessibility_id(if j == 0 {
                                                "vo-editor"
                                            } else {
                                                "vo2-editor"
                                            })
                                            .aria_label(if j == 0 { "VO" } else { "VO#2" })
                                            .readonly(true)
                                            .bordered(false)
                                            .font_family(self.prefs.fonts[0].clone())
                                            .text_size(px(self.prefs.sizes[0] as f32))
                                            .line_height(px(self.prefs.sizes[0] as f32 * 1.35))
                                            .h(relative(1.)),
                                    );
                                [grip.into_any_element(), pane.into_any_element()]
                            }),
                    ),
            )
            .when(refs > 0 && !self.nav.mode.timing(), |pane| {
                pane.child(div().flex_none().h(px(42.)).overflow_hidden()
                    .children(self.inline_translation(widths, cx)))
            })
            .child(
                bar()
                    .pt_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(if self.prefs.light {
                                rgb(0x824400).into()
                            } else {
                                cx.theme().warning
                            })
                            .truncate()
                            .child(if let Some((start, _)) = self.timing_hold {
                                format!("{} • {} …", tr("timing"), self.display_time(start))
                            } else {
                                status_line::single_line(&i18n::message(&self.message))
                            }),
                    )
                    .when(!self.message.is_empty() && self.timing_hold.is_none(), |row| {
                        row.child(controls::copy_message("copy-status", i18n::message(&self.message).into_owned(), cx).h(px(20.)))
                    })
                    .children(self.meters(cx)),
            );
        let editor = div()
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, w, cx| {
                // Recover a release lost outside the window or during a drive wake-up.
                if e.pressed_button != Some(MouseButton::Left) && this.selection.dragging {
                    this.selection.dragging = false;
                    cx.notify();
                }
                this.resize_editor(
                    e.position.x,
                    e.pressed_button != Some(MouseButton::Left),
                    w,
                    cx,
                );
                if this.movie_drag {
                    if e.pressed_button == Some(MouseButton::Left) {
                        this.movie_width =
                            Some((w.viewport_size().width - e.position.x - px(4.)).max(px(80.)));
                        cx.notify()
                    } else {
                        this.movie_drag = false
                    }
                }
                this.column_motion(
                    e.position.x,
                    e.pressed_button != Some(MouseButton::Left),
                    cx,
                );
                if let Some(drag) = this.drag {
                    if e.pressed_button == Some(drag.button()) {
                        this.move_wave(e.position.x, false, w, cx)
                    } else {
                        this.drag = None;
                        cx.notify()
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, e: &MouseUpEvent, w, cx| {
                    this.resize_editor(e.position.x, true, w, cx);
                    if std::mem::take(&mut this.selection.dragging) {
                        cx.notify();
                    }
                    this.nav.search.drag = None;
                    this.movie_drag = false;
                    this.column_motion(e.position.x, true, cx);
                    this.move_wave(e.position.x, true, w, cx)
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, e: &MouseUpEvent, w, cx| {
                    this.resize_editor(e.position.x, true, w, cx);
                    if std::mem::take(&mut this.selection.dragging) {
                        cx.notify();
                    }
                    this.nav.search.drag = None;
                    this.movie_drag = false;
                    this.column_motion(e.position.x, true, cx);
                    this.move_wave(e.position.x, true, w, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, e: &MouseUpEvent, w, cx| {
                    if matches!(this.drag, Some(timeline::Drag::Scroll { .. })) {
                        this.move_wave(e.position.x, true, w, cx)
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Middle,
                cx.listener(|this, e: &MouseUpEvent, w, cx| {
                    if matches!(this.drag, Some(timeline::Drag::Scroll { .. })) {
                        this.move_wave(e.position.x, true, w, cx)
                    }
                }),
            )
            .key_context("VssEditor")
            .when(
                cfg!(target_os = "macos") && !self.modal() && !self.dialog && !self.nav.alert,
                |d| {
                    let callbacks = self.nav.native.callbacks.clone();
                    let undo = cx.weak_entity();
                    let redo = undo.clone();
                    d.on_action(move |a: &native_menu::Invoke, w, cx| {
                        if let Some(handler) = callbacks.get(a) {
                            handler(&ClickEvent::default(), w, cx);
                        } else {
                            cx.propagate()
                        }
                    })
                    .on_action(move |_: &gpui_kit::component::input::Undo, w, cx| {
                        let _ = undo.update(cx, |e, cx| e.command("undo", w, cx));
                    })
                    .on_action(
                        move |_: &gpui_kit::component::input::Redo, w, cx| {
                            let _ = redo.update(cx, |e, cx| e.command("redo", w, cx));
                        },
                    )
                },
            )
            .on_action(
                cx.listener(|this, _: &navigation::ToggleMenu, w, cx| this.toggle_menu(w, cx)),
            )
            .capture_key_up(cx.listener(|this, event: &KeyUpEvent, w, cx| {
                if event.keystroke.key == "space"
                    && let Some((start, index)) = this.timing_hold.take()
                {
                    if this.can_time(w, cx)
                        && index == this.index
                        && let Some(end) = this.playhead
                    {
                        this.finish_timing(start, end, w, cx);
                    }
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                if this.modal() {
                    if event.keystroke.key == "escape" {
                        this.dismiss(w, cx)
                    }
                    cx.stop_propagation();
                    return;
                }
                if this.nav.menu.is_some() {
                    return;
                }
                let key = &event.keystroke;
                if this.actor_key(key, w, cx) || this.memory_key(key, w, cx) {
                    w.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                if this.tool_key(key, w, cx) {
                    return;
                }
                if this.drag.is_some() {
                    if key.key == "escape" {
                        this.drag = None;
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                if key.key == "escape" && this.timing_hold.take().is_some() {
                    this.message.clear();
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                if key.key == "space"
                    && key.modifiers == Modifiers::default()
                    && this.can_time(w, cx)
                {
                    if !event.is_held {
                        this.timing_hold = this.playhead.map(|start| (start, this.index));
                        this.message.clear();
                        cx.notify();
                    }
                    w.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                if this.shortcut(key, w, cx) || this.list_shortcut(key, w, cx) {
                    cx.stop_propagation();
                    return;
                }
                if matches!(
                    key.key.as_str(),
                    "up" | "down" | "home" | "end" | "pageup" | "pagedown"
                ) && this.list_focus.is_focused(w)
                    && key.modifiers == Modifiers::default()
                {
                    let h = this.scroll.0.borrow().base_handle.bounds().size.height;
                    let page = ((f32::from(h) / this.row_height()).floor() as usize).max(1);
                    let ids = this.nav.search.filtered.as_ref();
                    let n = ids.map_or(this.rows.len(), Vec::len);
                    if n == 0 {
                        return;
                    }
                    let current = ids.map_or(this.index, |ids| {
                        ids.binary_search(&this.index).unwrap_or(0)
                    });
                    let last = n - 1;
                    let index = match key.key.as_str() {
                        "home" => 0,
                        "end" => last,
                        "up" => current.saturating_sub(1),
                        "down" => (current + 1).min(last),
                        "pageup" => current.saturating_sub(page),
                        "pagedown" => (current + page).min(last),
                        _ => return,
                    };
                    let index = ids.map_or(index, |ids| ids[index]);
                    cx.stop_propagation();
                    this.run(Select(index), w, cx);
                    return;
                }
                if key.modifiers.alt
                    && this.audio.is_some()
                    && matches!(key.key.as_str(), "left" | "right" | "home" | "end")
                {
                    let cue = this.current();
                    let (start, span) = this.timeline.range(cue.0, cue.1);
                    let center = start + span / 2;
                    let target = match key.key.as_str() {
                        "home" => 0,
                        "end" => this.timeline.duration(),
                        "left" => center.saturating_sub(10000),
                        _ => center + 10000,
                    };
                    this.video.edge = None;
                    this.stop();
                    this.timeline.cursor = None;
                    this.timeline.seek(target);
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .child(self.navigation(w, cx))
            .when(self.nav.logs, |d| {
                d.child(
                    div()
                        .id("logs")
                        .h(px(90.))
                        .overflow_y_scroll()
                        .bg(cx.theme().secondary)
                        .children(self.nav.messages.iter().rev().enumerate().map(|(i, s)| {
                            let text = i18n::message(s).into_owned();
                            bar()
                                .child(div().flex_1().min_w_0().whitespace_normal().child(text.clone()))
                                .child(controls::copy_message(("copy-log", i), text, cx).h(px(22.)))
                        })),
                )
            })
            .when(self.voices.open && !self.prefs.panel, |d| {
                d.child(self.guide_bar(cx))
            })
            .when(self.voices.open && !self.prefs.panel, |d| {
                d.child(self.voice_panel(cx))
            })
            .child(div().flex_1().min_h_0().child({
                let mut panels = [
                    Some(
                        resizable_panel()
                            .size(px(270.))
                            .size_range(px(208.)..Pixels::MAX)
                            .child(audio_pane),
                    ),
                    Some(
                        resizable_panel()
                            .size_range(px(105.)..Pixels::MAX)
                            .child(list_pane),
                    ),
                    Some(
                        resizable_panel()
                            .size(px(155.))
                            .size_range(px(112.)..Pixels::MAX)
                            .child(text_pane),
                    ),
                ];
                let mut group = v_resizable(("editor-layout", self.prefs.order));
                for i in preferences::ORDERS[self.prefs.order] {
                    group = group.child(panels[i].take().unwrap())
                }
                group
            }));
        let editor = editor
            .relative()
            .children(self.floating_tool(w, cx))
            .when_some(self.nav.search.drag, |root, offset| {
                // During dragging, capture motion above the panel and waveform hitboxes.
                root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                            if e.pressed_button == Some(MouseButton::Left) {
                                this.nav.search.pos = Some(e.position - offset);
                            } else {
                                this.nav.search.drag = None;
                            }
                            cx.notify();
                        }))
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.nav.search.drag = None;
                                cx.notify();
                            }),
                        )
                        .on_mouse_up_out(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.nav.search.drag = None;
                                cx.notify();
                            }),
                        ),
                )
            });
        self.layer(editor, w, cx)
    }
}
#[cfg(test)]
fn create_editor(w: &mut Window, cx: &mut App) -> Entity<Editor> {
    editor_with_preferences(w, cx, Default::default())
}

fn editor_with_preferences(
    w: &mut Window,
    cx: &mut App,
    settings: preferences::StartupSettings,
) -> Entity<Editor> {
    let mut prefs = preferences::Prefs::from_settings(settings);
    let fields = ["00:00:00,000"; 2].map(|s| cx.new(|cx| InputState::new(w, cx).default_value(s)));
    let text = cx.new(|cx| TextareaState::new(w, cx));
    i18n::select(prefs.language);
    themes::init(&mut prefs, cx);
    let view = cx.new(|cx| Editor {
        prefs,
        setup: Default::default(),
        token: cx.new(|cx| {
            InputState::new(w, cx)
                .masked(true)
                .placeholder(tr("token.read"))
        }),
        dialogue: None,
        cinema_focus: cx.focus_handle(),
        rows: Vec::new(),
        index: 0,
        fields,
        text,
        name: "Subtitles.srt".into(),
        message: String::new(),
        dirty: false,
        dialog: false,
        separated: None,
        audio: None,
        media: None,
        streams: Default::default(),
        track: 0,
        ass: None,
        editing: Default::default(),
        actor_query: cx.new(|cx| InputState::new(w, cx).placeholder(tr("select_actor"))),
        actor_candidates: Default::default(),
        actor_slots: Default::default(),
        original_actor: Default::default(),
        last_actor: Default::default(),
        actor: cx.new(|cx| InputState::new(w, cx).placeholder(tr("actor_name"))),
        generation: 0,
        channels: Channels::All,
        filter: WaveFilter::Off,
        loading: false,
        gain: 100,
        timeline: Default::default(),
        tc: 0,
        tc_field: cx.new(|cx| InputState::new(w, cx).default_value("00:00:00,000")),
        loaded: false,
        raw_times: vec![],
        tm: Default::default(),
        references: [None, None],
        reference_fields: std::array::from_fn(|_| cx.new(|cx| TextareaState::new(w, cx))),
        timing_hold: None,
        selection: Default::default(),
        video: Default::default(),
        player: None,
        history: vec![],
        movie_width: None,
        editor_drag: None,
        movie_drag: false,
        drag: None,
        jobs: Default::default(),
        speech: speech::State::new(w, cx),
        voices: Default::default(),
        voice_name: cx.new(|cx| InputState::new(w, cx).placeholder(tr("actor_name"))),
        scenes: Default::default(),
        hover_edge: false,
        playhead: None,
        clock_id: 0,
        project_request: 0,
        save_pending: false,
        close_check: None,
        opening: None,
        project_setup: false,
        nav: Default::default(),
        redo: vec![],
        caption: String::new(),
        logo: shell::logo(),

        list_focus: cx.focus_handle(),
        scroll: Default::default(),
    });
    let input = view.read(cx).text.clone();
    input.update(cx, |field, cx| field.focus(w, cx));
    view.update(cx, |this, cx| {
        cx.observe(&input, |this, field, cx| {
            let text = field.read(cx).value().to_string();
            if !this.nav.mode.timing() && !this.rows.is_empty() && this.current().2 != text {
                this.begin_typing();
                this.nav.search.refresh.set(true);
                this.rows[this.index].2 = text;
                cx.notify();
            }
            this.highlight_text(cx)
        })
        .detach();
        cx.subscribe_in(&this.voice_name, w, |this, _, event, w, cx| {
            use gpui_kit::component::input::InputEvent;
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.commit_voice_name(w, cx);
            }
        })
        .detach();
        cx.observe(&this.token, |_, _, cx| cx.notify()).detach();
        cx.observe(&this.actor_query, |_, _, cx| cx.notify()).detach();
        cx.observe(&this.actor, |this, field, cx| {
            let name = field.read(cx).value().to_string();
            this.edit_actor(name, false, cx)
        })
        .detach();
        this.highlight_text(cx);
        if this.prefs.spell {
            this.load_spelling(cx);
        }
        this.schedule(cx);
        if this.prefs.notify_release || this.prefs.auto_download {
            this.check_release(false, true, w, cx);
        }
        let recent = this.prefs.recent.first().filter(|_| this.prefs.reopen).cloned();
        if let Some(path) = startup_project::choose(std::env::args_os().skip(1).map(PathBuf::from), recent) {
            this.open_project(path, w, cx);
        }
    });
    let editor = view.downgrade();
    w.on_window_should_close(cx, move |w, cx| {
        let Some(view) = editor.upgrade() else {
            return true;
        };
        view.update(cx, |this, cx| {
            if this.save_pending {
                this.message = tr("drive.wait").into();
                cx.notify();
                return false;
            }
            if this.dialog {
                return false;
            }
            if w.has_active_dialog(cx) {
                return false;
            }
            if !this.unsaved(cx) {
                return true;
            }
            this.command("exit", w, cx);
            false
        })
    });
    view
}
fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            navigation::bind_menu(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            let settings = cx
                .background_executor()
                .spawn(async {
                    plugin_files::bundle();
                    preferences::StartupSettings::read()
                });
            cx.spawn(async move |cx| {
                let prefs = settings.await;
                cx.update(|cx| {
                    let bounds = Bounds::centered(None, size(px(1120.), px(760.)), cx);
                    gpui_kit::open_window(
                        WindowOptions {
                            window_bounds: Some(WindowBounds::Windowed(bounds)),
                            window_min_size: Some(size(px(960.), px(670.))),
                            ..gpui_kit::component::TitleBar::window_options()
                        },
                        cx,
                        move |w, cx| editor_with_preferences(w, cx, prefs),
                    )
                    .detach_and_log_err(cx);
                });
            })
            .detach();
            // The default on Windows and Linux would quit before the final settings write.
            cx.set_quit_mode(QuitMode::Explicit);
            cx.on_app_quit(|cx| {
                updates::on_quit();
                let tail = preferences::pending_settings(cx);
                async move {
                    if let Some(task) = tail {
                        task.await;
                    }
                }
            })
            .detach();
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    if let Some(task) = preferences::pending_settings(cx) {
                        cx.spawn(async move |cx| {
                            task.await;
                            cx.update(|cx| {
                                if cx.windows().is_empty() {
                                    cx.quit();
                                }
                            });
                        })
                        .detach();
                    } else {
                        cx.quit();
                    }
                }
            })
            .detach();
            cx.activate(true)
        })
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use super::create_editor;
    use gpui_kit::{
        AppContext, Bounds, TestAppContext, WindowBounds, WindowOptions, px, size,
        test::TestWindowExt,
    };
    #[cfg(not(target_os = "macos"))]
    #[gpui_kit::test]
    async fn navigate_menu_by_keyboard(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(super::navigation::bind_menu);
        let (handle, editor) = cx
            .update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, create_editor))
            .await
            .unwrap();
        cx.update_window(handle, |_, w, cx| {
            editor.update(cx, |this, cx| {
                this.nav.project = Some("Frusna_vägar.vssprj".into());
                this.dirty = true;
                w.focus(&this.list_focus, cx);
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(editor.read(cx).caption, "Frusna_vägar •");
            for (key, index) in [("f10", 0), ("right", 1), ("left", 0), ("left", 6)] {
                w.press(key, cx);
                gpui_kit::component::menu::PopupMenu::begin_menu_bounds();
                w.render_frame(cx);
                assert!(!gpui_kit::component::menu::PopupMenu::take_menu_bounds().is_empty());
                assert_eq!(editor.read(cx).nav.menu.as_ref().map(|m| m.0), Some(index));
            }
            w.press("escape", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            assert!(editor.read(cx).nav.menu.is_none());
            assert!(editor.read(cx).list_focus.is_focused(w));
        })
        .unwrap();
    }
    #[gpui_kit::test]
    async fn manual_save_keeps_a_newer_draft(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (handle, editor) = cx
            .update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, create_editor))
            .await
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("draft.srt");
        std::fs::write(&path, "1\n00:00:01,000 --> 00:00:02,000\nOriginal\n").unwrap();
        cx.update_window(handle, |_, w, cx| {
            editor.update(cx, |e, cx| {
                e.act(super::Open, Some(path.clone()), w, cx).unwrap();
                e.text.update(cx, |f, cx| f.set_value("First", w, cx));
                e.act(super::Save, Some(path.clone()), w, cx).unwrap();
                e.text.update(cx, |f, cx| f.set_value("Second", w, cx));
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            let e = editor.read(cx);
            assert!(!e.save_pending && e.unsaved(cx));
            assert_eq!(e.text.read(cx).value().to_string(), "Second");
            assert!(std::fs::read_to_string(path).unwrap().contains("First"));
        });
    }
    #[gpui_kit::test]
    async fn empty_srt_save_and_close(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (handle, editor) = cx
            .update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, create_editor))
            .await
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.srt");
        std::fs::write(&path, "1\n00:00:01,000 --> 00:00:02,000\nTest\n").unwrap();
        cx.update_window(handle, |_, w, cx| {
            editor.update(cx, |e, cx| {
                e.prefs.shortcuts.clear();
                e.act(super::Open, Some(path.clone()), w, cx).unwrap();
                e.audio = Some(dir.path().join("test.wav"));
                e.list_edit(super::list_edit::Edit::Delete, w, cx);
                assert!(e.rows.is_empty() && e.unsaved(cx));
            });
            w.render_frame(cx);
            w.press("ctrl-s", cx);
            assert!(editor.read(cx).save_pending);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, _, cx| {
            editor.update(cx, |e, cx| {
                assert!(!e.save_pending);
                assert!(!e.dirty && !e.unsaved(cx));
                assert_eq!(std::fs::read(&path).unwrap(), b"\xef\xbb\xbf");
                e.dirty = true;
                assert!(e.unsaved(cx));
                std::fs::remove_file(&path).unwrap();
                assert!(e.unsaved(cx));
            });
        })
        .unwrap();
    }
    #[gpui_kit::test]
    async fn scene_dropdown_keeps_movie_preview_visible(cx: &mut TestAppContext) {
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
        cx.update_window(handle, |_, window, cx| {
            editor.update(cx, |this, cx| {
                this.streams.video = true;
                this.video.hidden = false;
                cx.notify();
            });
            window.render_frame(cx);
            window.click("scene-method", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            gpui_kit::component::menu::PopupMenu::begin_menu_bounds();
            window.render_frame(cx);
            assert!(window.find("popup-menu").bounds().size.width > px(0.));
            let state = editor.read(cx);
            assert!(!state.nav.alert && !state.modal());
            assert!(!state.video.hidden);
            let menus = gpui_kit::component::menu::PopupMenu::take_menu_bounds();
            assert!(menus.contains(&window.find("popup-menu").bounds()));
            window.press("escape", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            gpui_kit::component::menu::PopupMenu::begin_menu_bounds();
            window.render_frame(cx);
            assert!(gpui_kit::component::menu::PopupMenu::take_menu_bounds().is_empty());
        })
        .unwrap();
    }
    #[gpui_kit::test]
    async fn edit_timing_and_undo(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (handle, editor) = cx
            .update(|cx| {
                gpui_kit::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                            Default::default(),
                            size(
                                px(if cfg!(target_os = "macos") {
                                    1440.
                                } else {
                                    1600.
                                }),
                                px(760.),
                            ),
                        ))),
                        ..Default::default()
                    },
                    cx,
                    create_editor,
                )
            })
            .await
            .unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            editor.update(cx, |this, cx| {
                assert!(this.rows.is_empty());
                this.rows
                    .push(super::Cue(1000, 3500, "Pierwszy napis".into(), None));
                this.load(window, cx);
                this.streams.video = true;
                this.streams.subtitles.push(super::media::Track {
                    label: "English".into(),
                    codec: "ass".into(),
                    center: false,
                    channels: None,
                });
                this.streams.fps = super::media::Fps::parse("24000/1001");
                cx.notify()
            });
            window.render_frame(cx);
            assert!(window.find("movie").bounds().size.width > px(100.));
            editor.update(cx, |this, cx| {
                let before = this.rows.clone();
                this.swap_frames(window, cx);
                assert_eq!(this.fields[0].read(cx).value().to_string(), "00:00:01:00");
                assert_eq!(this.draft(cx).unwrap(), before[0]);
                this.swap_frames(window, cx);
                assert_eq!(this.rows, before);

                cx.notify()
            });
            window.render_frame(cx);
            assert!(editor.read(cx).nav.menu.is_none());
            if cfg!(target_os = "macos") {
                assert!(window.find("title-bar").bounds().size.width > px(1300.));
                let menus = cx.get_menus().unwrap();
                assert_eq!(menus[0].name.as_ref(), "VisualSubSync RS");
                assert_eq!(menus[1].name.as_ref(), super::tr("file"));
                assert!(!menus[1].items.is_empty());
                return;
            }
            let file = window.find("file-menu").bounds();
            let caption = window.find("title-bar").bounds();
            assert!(file.size.width > px(10.));
            let icon = window.find("vss-menu").bounds();
            assert!(icon.size.width <= px(30.) && icon.left() < px(5.));
            assert!(file.left() >= icon.right());
            assert!(window.find("help").bounds().right() <= caption.left());
            window.click("settings", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            if cfg!(target_os = "macos") {
                return;
            }
            window.render_frame(cx);
            let menu = window.find("popup-menu").bounds();
            window.click_at(
                "popup-menu",
                gpui_kit::point(menu.size.width * 0.5, px(50.)),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            if cfg!(target_os = "macos") {
                return;
            }
            window.render_frame(cx);
            window.find("prefs-bindings");
            window.click(("assign", 0usize), cx);
            window.press("ctrl-r", cx);
            assert_eq!(editor.read(cx).hint("open"), "");
            window.click("ok", cx);
            editor.update(cx, |this, cx| {
                assert_eq!(this.hint("open"), "Ctrl+R");
                this.preferences_at(3, window, cx);
            });
            window.render_frame(cx);
            window.click("reset-keys", cx);
            window.click("cancel", cx);
            editor.update(cx, |this, _| {
                assert_eq!(this.hint("open"), "Ctrl+R");
                assert_eq!(this.hint("clear_selection"), "F7");
                this.prefs.shortcuts.clear();
            });
            window.render_frame(cx);
            window.click("file-menu", cx);
            assert!(editor.read(cx).nav.menu.is_some());
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            if cfg!(target_os = "macos") {
                editor.update(cx, |this, cx| this.command("new", window, cx));
                return;
            }
            window.render_frame(cx);
            let menu = window.find("popup-menu").bounds();
            window.click_at(
                "popup-menu",
                gpui_kit::point(menu.size.width * 0.5, px(16.)),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            editor.update(cx, |this, cx| {
                this.streams.video = true;
                this.streams.fps = super::media::Fps::parse("24000/1001");
                assert!(this.rows.is_empty());
                this.rows
                    .push(super::Cue(1000, 3500, "Pierwszy napis".into(), None));
                this.load(window, cx);
                cx.notify()
            });
            window.render_frame(cx);
            assert!(editor.read(cx).project_setup);
            assert!(window.find("program-tc").bounds().size.width > px(10.));
            window.click("set_tc", cx);
            assert!(!editor.read(cx).project_setup);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(editor.read(cx).nav.menu.is_none());
            let movie = window.find("movie").bounds();
            let split = window.find("movie-split").bounds().center();
            assert!(
                (f32::from(movie.size.width) / f32::from(movie.size.height) - 16. / 9.).abs()
                    < 0.05,
                "{movie:?}"
            );
            window.drag(split, split - gpui_kit::point(px(65.), px(0.)), cx);
            assert!(window.find("movie").bounds().size.width > movie.size.width + px(30.));
            window.click("video", cx);
            assert!(editor.read(cx).video.hidden);
            window.click("video", cx);
            editor.update(cx, |this, cx| {
                this.streams = Default::default();
                cx.notify()
            });
            window.render_frame(cx);
            let grip = window.find(("resize", 1usize)).bounds().center();
            window.drag(grip, grip + gpui_kit::point(px(35.), px(0.)), cx);
            assert!(window.find(("resize", 1usize)).bounds().center().x > grip.x + px(20.));
            let start = window.find(("column", 1usize)).bounds().center();
            let end = window.find(("column", 2usize)).bounds().center();
            window.drag(start, end, cx);
            assert!(
                window.find(("column", 1usize)).bounds().center().x
                    > window.find(("column", 2usize)).bounds().center().x
            );
            window.click("center", cx);
            assert_eq!(editor.read(cx).channels, super::Channels::Center);
            window.click("all", cx);
            editor.update(cx, |this, cx| {
                this.text
                    .update(cx, |field, cx| field.set_value("", window, cx));
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            assert!(editor.read(cx).rows[0].2.is_empty());
            editor.update(cx, |this, cx| {
                let tmp = tempfile::tempdir().unwrap();
                let path = tmp.path().join("test.srt");
                std::fs::write(&path, "source").unwrap();
                this.prefs.document(Some(path.clone()));
                this.autosave(cx).unwrap();
                let saved = std::fs::read_to_string(this.prefs.last.as_ref().unwrap()).unwrap();
                assert!(saved.starts_with('\u{feff}'));
                assert!(!saved.contains("Pierwszy napis"));
                assert_eq!(std::fs::read_to_string(&path).unwrap(), "source");
                let copy = this.prefs.last.clone().unwrap();
                std::fs::rename(&copy, tmp.path().join("moved.srt")).unwrap();
                this.autosave(cx).unwrap();
                assert!(
                    !copy.exists(),
                    "identical content must not touch the project disk"
                );
                super::subtitle_save::save(&path, "next", this.prefs.backup, false, &[]).unwrap();
                assert_eq!(
                    std::fs::read_to_string(tmp.path().join("test.srt.bak")).unwrap(),
                    "source"
                );
                this.prefs.document(None);
            });
            window.press("ctrl-enter", cx);
            assert!(editor.read(cx).rows[0].2.is_empty());
            window.press("ctrl-z", cx);
            editor.update(cx, |this, cx| {
                this.dirty = false;
                this.audio = Some("test.wav".into());
                this.timeline.samples = vec![vss_dark::audio::Peak::default(); 1_080_000].into();
                this.timeline.summary = vss_dark::audio::overview(&this.timeline.samples).into();
                cx.notify()
            });
            window.render_frame(cx);
            editor.update(cx, |this, cx| {
                this.streams.duration_ms = 12000;
                let pos = this.begin(super::progress::AUDIO, cx);
                pos.store(6000, std::sync::atomic::Ordering::Relaxed);
                assert_eq!(this.meters(cx).len(), 1);
                cx.notify()
            });
            window.render_frame(cx);
            editor.update(cx, |this, cx| {
                this.finish_job(super::progress::AUDIO, super::tr("waveform_ready"));
                assert!(
                    this.message.starts_with(super::tr("waveform_ready"))
                        && this.message.ends_with(" s")
                );
                assert!(this.meters(cx).is_empty());
                cx.notify()
            });
            window.click("zoom_in", cx);
            window.render_frame(cx);
            assert_eq!(editor.read(cx).timeline.zoom, Some(6000));
            window.click("zoom_reset", cx);
            window.render_frame(cx);
            assert_eq!(
                editor.read(cx).timeline.zoom,
                Some(editor.read(cx).timeline.duration())
            );
            editor.update(cx, |this, cx| {
                this.timeline.zoom = None;
                cx.notify()
            });
            window.render_frame(cx);
            window.click("+", cx);
            assert_eq!(editor.read(cx).gain, 125);
            let wheel = |v| gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., v));
            window.scroll("waveform", wheel(-3.), cx);
            assert_eq!(editor.read(cx).timeline.offset, Some(3000));
            window.scroll("waveform", wheel(4.), cx);
            assert_eq!(editor.read(cx).timeline.offset, Some(0));
            window.click("follow_subtitle", cx);
            let rect = window.find("waveform").bounds();
            let at = |ms: f32| {
                gpui_kit::point(
                    rect.left() + rect.size.width * (ms / 12000.),
                    rect.center().y,
                )
            };
            window.drag(at(3500.), at(4150.), cx);
            assert!(editor.read(cx).rows[0].1 > 4000);
            window.press("ctrl-z", cx);
            assert_eq!(editor.read(cx).rows[0].1, 3500);
            window.drag(at(1000.), at(1500.), cx);
            assert!(editor.read(cx).rows[0].0 > 1400);
            window.press("ctrl-z", cx);
            assert_eq!(editor.read(cx).rows[0].0, 1000);
            let strip = window.find("overview").bounds();
            let knob = gpui_kit::point(strip.left() + px(10.), strip.bottom() - px(5.));
            window.drag(knob, knob + gpui_kit::point(px(100.), px(0.)), cx);
            assert!(editor.read(cx).timeline.offset.unwrap() > 500000);
            editor.update(cx, |this, _| this.dirty = false);
            window.click("overview", cx);
            assert!(editor.read(cx).timeline.offset.unwrap() > 5_000_000);
            window.press("alt-end", cx);
            assert_eq!(editor.read(cx).timeline.offset, Some(10_788_000));
            window.click("follow_subtitle", cx);
            assert_eq!(editor.read(cx).timeline.offset, None);
            assert!(!editor.read(cx).dirty);
            editor.update(cx, |this, cx| {
                this.streams.fps = super::media::Fps::parse("25/1");
                cx.notify()
            });
            window.render_frame(cx);
            window.click("+5fs", cx);
            assert_eq!(editor.read(cx).rows[0].0, 1200);
            assert_eq!(
                editor.read(cx).fields[0].read(cx).value().to_string(),
                "00:00:01,200"
            );
            window.press("alt-insert", cx);
            assert_eq!(editor.read(cx).rows.len(), 2);
            window.press("ctrl-z", cx);
            assert_eq!(editor.read(cx).rows.len(), 1);
            window.press("ctrl-z", cx);
            assert_eq!(editor.read(cx).rows[0].0, 1000);
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.click_with_options(
                "column-header",
                gpui_kit::test::ClickOptions::new().with_button(gpui_kit::MouseButton::Right),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let menu = window.find("popup-menu").bounds();
            window.click_at(
                "popup-menu",
                gpui_kit::point(menu.size.width * 0.5, px(16.)),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(editor.read(cx).prefs.hidden, 1);
            editor.update(cx, |this, cx| {
                this.prefs.hidden = 0;
                cx.notify()
            });
            window.render_frame(cx);
            window.click_with_options(
                0usize,
                gpui_kit::test::ClickOptions::new().with_button(gpui_kit::MouseButton::Right),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let menu = window.find("popup-menu").bounds();
            window.click_at(
                "popup-menu",
                gpui_kit::point(menu.size.width * 0.5, px(16.)),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(editor.read(cx).rows.len(), 2);
            assert_eq!(editor.read(cx).rows[0].0, 0);
            assert_eq!(editor.read(cx).rows[0].1, 1000);
            window.press("ctrl-z", cx);
            let audio = window.find("audio-pane").bounds();
            let list = window.find("list-pane").bounds();
            let edit = window.find("text-pane").bounds();
            let start = gpui_kit::point(list.center().x, list.top());
            window.drag(start, start + gpui_kit::point(px(0.), px(32.)), cx);
            assert!(window.find("audio-pane").bounds().size.height > audio.size.height);
            let start = gpui_kit::point(edit.center().x, edit.top());
            window.drag(start, start - gpui_kit::point(px(0.), px(30.)), cx);
            assert!(window.find("text-pane").bounds().size.height > edit.size.height);
            editor.update(cx, |this, cx| {
                this.rows.resize(100, this.rows[0].clone());
                cx.notify()
            });
            window.render_frame(cx);
            let bounds = editor.read(cx).scroll.0.borrow().base_handle.bounds();
            let thumb = gpui_kit::point(bounds.right() - px(5.), bounds.top() + px(6.));
            window.drag(thumb, thumb + gpui_kit::point(px(0.), px(52.)), cx);
            assert!(editor.read(cx).scroll.0.borrow().base_handle.offset().y < px(-30.));
            window.click("list-pane", cx);
            window.press("home", cx);
            window.press("down", cx);
            assert_eq!(editor.read(cx).index, 1);
            window.press("pagedown", cx);
            assert!(editor.read(cx).index > 2);
            window.press("pageup", cx);
            assert_eq!(editor.read(cx).index, 1);
            window.press("end", cx);
            assert_eq!(editor.read(cx).index, 99);
            window.press("up", cx);
            assert_eq!(editor.read(cx).index, 98);
            window.press("home", cx);
            assert_eq!(editor.read(cx).index, 0);
            editor.update(cx, |this, cx| this.command("focus_editor", window, cx));
            window.press("end", cx);
            assert_eq!(editor.read(cx).index, 0);
            assert_eq!(super::with_bom("\u{feff}A").as_bytes(), b"\xef\xbb\xbfA");
            assert_eq!(super::with_bom("A").as_bytes(), b"\xef\xbb\xbfA");
            editor.update(cx, |this, cx| {
                this.streams.fps = super::media::Fps::parse("25/1");
                this.install(
                    "1\n00:00:01,005 --> 00:00:02,035\n[żółty] (fiolet)\n",
                    false,
                    "test.srt".into(),
                    window,
                    cx,
                )
                .unwrap();
                assert_eq!((this.rows[0].0, this.rows[0].1), (1000, 2040));
                cx.notify()
            });
            window.render_frame(cx);
            for order in 0..6 {
                editor.update(cx, |this, cx| {
                    this.prefs.order = order;
                    cx.notify()
                });
                window.render_frame(cx);
                let top = ["audio-pane", "list-pane", "text-pane"]
                    .map(|id| window.find(id).bounds().top());
                let [a, b, c] = super::preferences::ORDERS[order];
                assert!(top[a] < top[b] && top[b] < top[c]);
                let toolbar = window.find("wave-toolbar").bounds();
                let play = window.find("play").bounds();
                assert_eq!(toolbar.size.height, px(38.));
                assert!((play.center().y - toolbar.center().y).abs() <= px(1.));
                assert!(toolbar.bottom() <= window.find("audio-pane").bounds().bottom());
            }
            editor.update(cx, |this, cx| {
                this.prefs.order = 0;
                cx.notify()
            });
            window.render_frame(cx);
            editor.update(cx, |this, cx| this.command("voices", window, cx));
            window.render_frame(cx);
            assert!(editor.read(cx).prefs.panel);
            if editor.read(cx).setup.known {
                window.click("change-token", cx);
                window.render_frame(cx);
            }
            assert!(window.find("hf-token").bounds().size.width > px(10.));
            window.click("guide", cx);
            window.render_frame(cx);
            window.click("entire_video", cx);
            assert!(editor.read(cx).jobs[2].is_none());
            window.click("first_5_min", cx);
            assert!(editor.read(cx).jobs[2].is_none());
            window.click("SRT → ASS", cx);
            assert!(editor.read(cx).ass.is_some());
            editor.update(cx, |this, cx| {
                this.voices.fake_voice();
                assert!(this.voices.highlight(1000, 2040).is_some());
                assert!(this.voices.highlight(2040, 3040).is_none());
                cx.notify()
            });
            window.render_frame(cx);
            window.click("voice-name", cx);
            window.input("Łukasz", cx);
            window.click("fill_actor_column", cx);
            assert!(editor.read(cx).output().unwrap().contains(",Łukasz,"));
            window.press("ctrl-z", cx);
            assert_eq!(editor.read(cx).rows[0].3.as_ref().unwrap().actor, "");
            window.press("ctrl-z", cx);
            assert!(editor.read(cx).ass.is_none());
            editor.update(cx, |this, cx| {
                this.reset_voices();
                this.voices.open = false;
                cx.notify()
            });
            window.render_frame(cx);
            let data = concat!(
                "[Events]\n",
                "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
                "Dialogue: 0,0:00:00.10,0:00:00.90,Default,Anna,0,0,0,,Witaj\n",
                "Dialogue: 0,0:00:02.00,0:00:04.00,Default,Anna,0,0,0,,Anna\n",
                "Dialogue: 0,0:00:05.00,0:00:06.00,Default,Annabelle,0,0,0,,Inna",
            );
            editor.update(cx, |this, cx| {
                this.install(data, true, "Sample.ass".into(), window, cx)
                    .unwrap();
                cx.notify()
            });
            window.render_frame(cx);
            assert_eq!(window.find("actor").value(), Some("Anna"));
            assert_eq!(editor.read(cx).rows[0].0, 100);
            window.click(("scene-start", 0usize), cx);
            assert!(editor.read(cx).rows[0].3.as_ref().unwrap().scene);
            window.press("ctrl-z", cx);
            assert!(!editor.read(cx).rows[0].3.as_ref().unwrap().scene);
            editor.update(cx, |this, cx| this.open_dialogue(window, cx));
            window.render_frame(cx);
            window.click("pages", cx);
            window.click("legacy", cx);
            window.click(("docx-tab", 3usize), cx);
            window.render_frame(cx);
            window.click(("card-color", 2usize), cx);
            window.click(("highlight-color", 8usize), cx);
            editor
                .read(cx)
                .dialogue
                .as_ref()
                .unwrap()
                .verify_choices(cx);
            window.click(("docx-tab", 1usize), cx);
            window.click("docx-close", cx);
            window.render_frame(cx);
            window.click("actor", cx);
            window.press("ctrl-a", cx);
            editor.update(cx, |this, _| this.selection.range(0, 1));
            window.input("Julia", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            for row in &editor.read(cx).rows[..2] {
                assert_eq!(row.3.as_ref().unwrap().actor, "Julia");
            }
            window.press("ctrl-enter", cx);
            assert_eq!(editor.read(cx).rows[0].3.as_ref().unwrap().actor, "Julia");
            window.press("ctrl-z", cx);
            assert_eq!(window.find("actor").value(), Some("Anna"));
            window.click("actor", cx);
            window.press("ctrl-a", cx);
            window.input("KENT", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("rename_all", cx);
            let names = |e: &super::Editor| {
                e.rows
                    .iter()
                    .map(|r| r.3.as_ref().unwrap().actor.clone())
                    .collect::<Vec<_>>()
            };
            assert_eq!(names(editor.read(cx)), ["KENT", "KENT", "Annabelle"]);
            assert_eq!(editor.read(cx).rows[1].2, "Anna");
            window.press("ctrl-z", cx);
            assert_eq!(names(editor.read(cx)), ["Anna", "Anna", "Annabelle"]);
            let wave = window.find("waveform").bounds();
            let at =
                |ms: f32| gpui_kit::point(wave.size.width * (ms / 12000.), wave.size.height * 0.5);
            let before = editor.read(cx).rows.clone();
            window.click_at("waveform", at(3000.), cx);
            assert_eq!(editor.read(cx).index, 0);
            window.click_with_options(
                "waveform",
                gpui_kit::test::ClickOptions::new()
                    .with_offset(at(3000.))
                    .with_count(2),
                cx,
            );
            assert_eq!(editor.read(cx).index, 1);
            window.click_at("waveform", at(2000.), cx);
            window.click_at("waveform", at(7000.), cx);
            assert_eq!(before, editor.read(cx).rows);
        })
        .unwrap();
        let folder = tempfile::tempdir().unwrap();
        let en = folder.path().join("en.srt");
        let out = folder.path().join("pl.srt");
        cx.update_window(handle, |_, window, cx| {
            let fr = folder.path().join("fr.srt");
            std::fs::write(&en, "1\n10:00:01,000 --> 10:00:02,000\nHello\n").unwrap();
            std::fs::write(&fr, "1\n10:00:01,200 --> 10:00:01,900\nBonjour\n").unwrap();
            editor.update(cx, |this, cx| {
                this.loaded = false;
                this.dirty = false;
                this.streams.fps = super::media::Fps::parse("24000/1001");
                this.reference(0, en.clone(), false, window, cx).unwrap();
                this.reference(1, fr, false, window, cx).unwrap();
                assert!(this.rows[0].2.is_empty());
                this.tc_field
                    .update(cx, |s, cx| s.set_value("10:00:00", window, cx));
                this.set_tc(window, cx).unwrap();
                assert_eq!((this.rows[0].0, this.rows[0].1), (1001, 2002));
                assert_eq!(this.reference_text(0, 0), "Hello");
                assert_eq!(this.reference_text(1, 0), "Bonjour");
                this.text
                    .update(cx, |s, cx| s.set_value("Cześć", window, cx));
                this.act(super::Save, Some(out.clone()), window, cx)
                    .unwrap();
                assert!(this.save_pending);
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            editor.update(cx, |this, cx| {
                assert!(!this.save_pending);
                let result = std::fs::read_to_string(out).unwrap();
                assert!(
                    result.contains("10:00:01,001")
                        && result.contains("Cześć")
                        && !result.contains("Hello")
                        && !result.contains("Bonjour")
                );
                assert!(this.act(super::Save, Some(en), window, cx).is_err());
                cx.notify()
            });
            window.render_frame(cx);
            for i in 0..2usize {
                let grip = window.find(("editor-split", i)).bounds().center();
                window.drag(grip, grip + gpui_kit::point(px(35.), px(0.)), cx);
                window.render_frame(cx);
                assert!(window.find(("editor-split", i)).bounds().center().x > grip.x + px(20.));
            }
            for (i, expected) in ["Hello", "Bonjour"].into_iter().enumerate() {
                let field = editor.read(cx).reference_fields[i].clone();
                field.update(cx, |input, cx| input.focus(window, cx));
                window.press("ctrl-a", cx);
                window.render_frame(cx);
                window.press("ctrl-c", cx);
                assert_eq!(
                    cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
                    Some(expected)
                );
                window.press("backspace", cx);
                window.render_frame(cx);
                assert_eq!(field.read(cx).value().to_string(), expected);
            }
            assert!(window.find(("column", 5usize)).bounds().size.width > px(40.));
        })
        .unwrap();
    }
}
