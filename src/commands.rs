use super::*;
use gpui_kit::component::dialog::{Cancel, Confirm, DialogFooter};
pub fn centered(text: impl Into<SharedString>) -> Div {
    div().w_full().text_center().child(text.into())
}
pub fn footer(
    ok: &'static str,
    cancel: Option<&'static str>,
    cx: &App,
) -> impl IntoElement + use<> {
    dialog_actions(ok, cancel, false, cx)
}
pub fn preferences_footer(ok: &'static str, cx: &App) -> impl IntoElement + use<> {
    dialog_actions(ok, Some(tr("cancel")), true, cx)
}
fn dialog_actions(
    ok: &'static str,
    cancel: Option<&'static str>,
    primary: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let anchor = cx.focus_handle();
    let no = anchor.clone();
    DialogFooter::new()
        .w_full()
        .justify_center()
        .child(div().absolute().size(px(0.)).track_focus(&anchor))
        .when_some(cancel, move |d, text| {
            d.child(
                ui_button("cancel", cx)
                    .label(text)
                    .on_click(move |_, w, cx| no.dispatch_action(&Cancel, w, cx)),
            )
        })
        .child(
            ui_button("ok", cx)
                .when(primary, |b| b.primary().min_w(px(76.)))
                .when(!primary, |b| b.indicate(true, cx))
                .label(ok)
                .on_click(move |_, w, cx| {
                    anchor.dispatch_action(&Confirm { secondary: false }, w, cx)
                }),
        )
}
use std::rc::Rc;

pub(super) fn open_folder(
    folder: PathBuf,
    cx: &App,
    report: impl FnOnce(String, &mut App) + 'static,
) {
    let task = cx
        .background_executor()
        .spawn(async move { fs::create_dir_all(&folder).map(|_| folder) });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| match result {
            Ok(path) => cx.open_with_system(&path),
            Err(error) => report(error.to_string(), cx),
        });
    })
    .detach();
}

fn save_project_file(
    path: &std::path::Path,
    original: Option<&std::path::Path>,
    data: &str,
) -> Result<(), String> {
    if original.is_some_and(|p| {
        p == path
            || path
                .canonicalize()
                .is_ok_and(|f| p.canonicalize().ok() == Some(f))
    }) {
        return Err("choose_a_different_name_for_the_project_copy".into());
    }
    preferences::write(path, with_bom(data).as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod project_save_tests {
    #[test]
    fn project_save_preserves_original_and_reports_failure() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("old.vssprj");
        std::fs::write(&original, "old").unwrap();
        let alias = dir.path().join(".").join("old.vssprj");
        assert!(super::save_project_file(&alias, Some(&original), "new").is_err());
        assert_eq!(std::fs::read(&original).unwrap(), b"old");
        let copy = dir.path().join("copy.vssprj");
        super::save_project_file(&copy, Some(&original), "first").unwrap();
        super::save_project_file(&copy, None, "second").unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), b"\xef\xbb\xbfsecond");
        assert!(super::save_project_file(&dir.path().join("missing/a.vssprj"), None, "").is_err());
    }
}

// A failed read must never authorize discarding changes.
fn empty_srt_on_disk(path: &std::path::Path) -> bool {
    use std::io::Read;
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let mut bytes = Vec::new();
    file.take(4).read_to_end(&mut bytes).is_ok() && (bytes.is_empty() || bytes == b"\xef\xbb\xbf")
}

#[cfg(test)]
mod close_tests {
    #[test]
    fn only_empty_srt_can_skip_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("empty.srt");
        assert!(!super::empty_srt_on_disk(&file));
        for (bytes, empty) in [
            (&b""[..], true),
            (&b"\xef\xbb\xbf"[..], true),
            (&b"\xef\xbb\xbfx"[..], false),
            (&b"x"[..], false),
        ] {
            std::fs::write(&file, bytes).unwrap();
            assert_eq!(super::empty_srt_on_disk(&file), empty);
        }
    }
}

impl Editor {
    pub fn unsaved(&self, cx: &App) -> bool {
        self.dirty
            || (!self.rows.is_empty() && self.draft(cx).as_ref().ok() != Some(self.current()))
    }
    pub fn discard(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        // A second close request can go straight to confirmation even if the drive is asleep.
        let retry = self.close_check.take().is_some();
        if retry && self.message == tr("drive.wait") {
            self.message.clear();
        }
        if self.save_pending {
            self.message = tr("drive.wait").into();
            cx.notify();
            return;
        }
        if !self.unsaved(cx) {
            action(self, w, cx);
            return;
        }
        if !retry
            && self.rows.is_empty()
            && self.nav.project.is_none()
            && let Some(path) = self.prefs.source.clone()
            && web::extension(&path) == Some("srt")
        {
            let session = self.prefs.session;
            let task = cx
                .background_executor()
                .spawn(async move { empty_srt_on_disk(&path) });
            self.message = tr("drive.wait").into();
            cx.notify();
            self.close_check = Some(cx.spawn_in(w, async move |weak, cx| {
                let empty = task.await;
                let _ = cx.update(|w, cx| {
                    weak.update(cx, |this, cx| {
                        if let Some(task) = this.close_check.take() {
                            task.detach();
                        }
                        if this.message == tr("drive.wait") && !this.save_pending {
                            this.message.clear();
                            cx.notify();
                        }
                        if this.prefs.session != session
                            || !this.rows.is_empty()
                            || this.save_pending
                            || this.dialog
                            || w.has_active_dialog(cx)
                            || this.nav.project.is_some()
                        {
                            return;
                        }
                        if empty {
                            action(this, w, cx);
                        } else {
                            this.confirm_discard(w, cx, action);
                        }
                    })
                });
            }));
            return;
        }
        self.confirm_discard(w, cx, action);
    }

    fn confirm_discard(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let draft = self.draft(cx);
        let view = cx.weak_entity();
        let action = Rc::new(action);
        w.open_alert_dialog(cx, move |a, _, cx| {
            let a = a.centered();
            let view = view.clone();
            let action = action.clone();
            let draft = draft.clone();
            a.confirm()
                .title(centered(tr("unsaved_changes")))
                .description(centered(tr("discard_unsaved_changes")))
                .footer(footer(tr("yes"), Some(tr("no")), cx))
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |this, cx| {
                        if this.draft(cx) == draft {
                            action(this, w, cx)
                        }
                    });
                    true
                })
        });
        cx.notify()
    }
    pub fn input_command(&mut self, id: &'static str, w: &mut Window, cx: &mut Context<Self>) {
        let title = tr(match id {
            "markers" => "dialogue_markers_no_spaces",
            "selection_delay" => "shift_selected_subtitles_in_ms",
            _ => "shift_all_subtitles_in_ms",
        });
        let value = if id == "markers" {
            self.prefs.markers.clone()
        } else {
            String::new()
        };
        let input = cx.new(|cx| InputState::new(w, cx).default_value(value));
        let v = cx.weak_entity();
        w.open_dialog(cx, move |d, _, cx| {
            let d = d.centered();
            let v = v.clone();
            let input = input.clone();
            d.title(centered(title))
                .child(Input::new(&input))
                .footer(footer("OK", Some(tr("cancel")), cx))
                .on_ok(move |_, w, cx| {
                    let value = input.read(cx).value().trim().to_owned();
                    v.update(cx, |this, cx| {
                        let result = this.edit_value(id, &value, w, cx);
                        if let Err(msg) = result {
                            this.message = msg;
                            cx.notify();
                            return false;
                        }
                        true
                    })
                    .unwrap_or(true)
                })
        });
        cx.notify()
    }
    fn edit_value(
        &mut self,
        id: &str,
        value: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let invalid = tr("invalid_value");
        match id {
            "markers" => {
                self.prefs.markers = value.chars().filter(|c| !c.is_whitespace()).collect();
                self.persist_settings(cx);
            }
            "delay" | "selection_delay" => {
                if self.nav.mode.locked() || self.rows.is_empty() {
                    return Ok(());
                }
                let delta = value
                    .parse::<i64>()
                    .ok()
                    .filter(|d| d.unsigned_abs() < 36_000_000_000)
                    .ok_or(invalid)?;
                let mut rows = self.rows.clone();
                let draft = self.draft(cx)?;
                rows[self.index] = draft.clone();
                let shift = |items: &mut [Cue]| {
                    project::shift(items, delta.max(0) as u64, (-delta).max(0) as u64)
                };
                let track = wave_track::Track(self.nav.search.delivery);
                let selected = (id == "selection_delay").then(|| self.selection.targets(self.index));
                for (i, row) in rows.iter_mut().enumerate() {
                    if !track.shows(row) || selected.as_ref().is_some_and(|ids| !ids.contains(&i)) { continue; }
                    shift(std::slice::from_mut(row))?;
                    if self.ass.is_none() && let Some(rate) = self.streams.fps {
                        (row.0,row.1) = rate.align(row.0,row.1);
                    }
                }
                self.stop();
                self.rows[self.index] = draft;
                self.checkpoint();
                self.rows = rows;
                self.load(w, cx);
                self.refresh_report(w,cx);
                cx.notify()
            }
            _ => return Err(invalid.into()),
        }
        Ok(())
    }
    pub fn reset_project(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.stop();
        self.generation += 1;
        self.nav.search.delivery = None;
        self.nav.search.filtered = None;
        self.reset_voices();
        self.scenes = Default::default();
        self.jobs = Default::default();
        self.loading = false;
        self.media = None;
        self.separated = None;
        self.audio = None;
        self.streams = Default::default();
        self.video = Default::default();
        self.timeline = Default::default();
        self.track = 0;
        self.nav.project = None;
        self.nav.requested_track = None;
        self.nav.legacy = false;
        self.nav.project_extra.clear();
        self.movie_width = None;
        self.gain = 100;
        self.filter = WaveFilter::Off;
        self.channels = Channels::All;
        self.tc = 0;
        self.ass = None;
        self.references = [None, None];
        self.loaded = false;
        self.dirty = false;
        self.name = "Subtitles.srt".into();
        self.rows.clear();
        self.selection = Default::default();
        self.index = 0;
        self.raw_times.clear();
        self.tm = Default::default();
        self.actor_slots.take();
        self.history.clear();
        self.redo.clear();
        self.prefs.document(None);
        self.message.clear();
        self.load(w, cx);
        cx.notify()
    }
    pub fn project_folder(&self) -> Option<PathBuf> {
        self.nav
            .project
            .as_ref()
            .or(self.prefs.source.as_ref())
            .or(self.media.as_ref())?
            .parent()
            .map(|p| p.to_owned())
    }
    pub fn pick_config(&mut self, id: &'static str, w: &mut Window, cx: &mut Context<Self>) {
        if id == "write" {
            let name = self
                .nav
                .project
                .as_ref()
                .or(self.prefs.source.as_ref())
                .map(|p| {
                    p.with_extension(if self.nav.legacy {
                        "rs.vssprj"
                    } else {
                        "vssprj"
                    })
                })
                .unwrap_or_default();
            self.pick_output(
                name,
                vec![("VisualSubSync", vec!["vssprj"])],
                w,
                cx,
                |this, path, _, cx| {
                    if let Err(e) = this.write_project(path, cx) {
                        this.message = e
                    }
                    cx.notify()
                },
            );
            return;
        }
        let picker = AsyncFileDialog::new().set_parent(w);
        self.dialog = true;
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let file = match id {
                "project" => {
                    picker
                        .add_filter("VisualSubSync", &["vssprj"])
                        .pick_file()
                        .await
                }
                _ => {
                    picker
                        .add_filter("VisualSubSync RS", &["json", "ini"])
                        .pick_file()
                        .await
                }
            };
            let path = file.map(|file| file.path().to_owned());
            let preset = match &path {
                Some(path) if id != "project" => {
                    let path = path.clone();
                    Some(
                        cx.background_executor()
                            .spawn(async move { fs::read(path).map_err(|e| e.to_string()) })
                            .await,
                    )
                }
                _ => None,
            };
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.dialog = false;
                    cx.notify();
                    if let Some(path) = path {
                        if let Some(data) = preset {
                            if let Err(e) =
                                data.and_then(|bytes| this.apply_preset(path, bytes, w, cx))
                            {
                                this.message = e;
                            }
                        } else {
                            this.open_project(path, w, cx);
                        }
                    }
                })
            });
        })
        .detach()
    }
    fn apply_preset(
        &mut self,
        path: PathBuf,
        bytes: Vec<u8>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ini"))
        {
            let data = project_files::decode(bytes)?;
            let bindings = project_files::preset_keys(&data);
            if bindings.is_empty() {
                return Err(tr("invalid_value").into());
            }
            for (id, key) in bindings {
                self.prefs.shortcuts.insert(id.to_owned(), key);
            }
            self.persist_settings(cx);
            return Ok(());
        }
        let v: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let keys = serde_json::from_value(v["shortcuts"].clone()).map_err(|e| e.to_string())?;
        self.prefs.shortcuts = keys;
        if let Some(b) = v["alternating"].as_bool() {
            self.prefs.alternating = b
        }
        if let Some(n) = v["order"].as_u64() {
            self.prefs.order = n.min(5) as usize
        }
        if let Some(n) = v["hidden"].as_u64() {
            self.prefs.hidden = n as u32 & columns::MASK
        }
        if let Some(b) = v["frames"].as_bool() {
            self.change_time_mode(b, self.streams.fps, w, cx);
        }
        self.persist_settings(cx);
        Ok(())
    }
    fn remember(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        project_files::remember(&mut self.prefs.recent, path.clone());
        self.nav.project = Some(path);
        self.persist_settings(cx)
    }
    pub(super) fn write_project(
        &mut self,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let source = self
            .prefs
            .source
            .as_ref()
            .ok_or(tr("save_the_translation_first"))?;
        let mut rows = self.rows.clone();
        if let Some(row) = rows.get_mut(self.index) {
            row.3 = self.draft(cx)?.3;
        }
        // A converted document must be saved as ASS before changing the project link.
        if self.ass.is_some() && web::extension(source) != Some("ass") {
            return Err(tr("converted_to_ass_save_as_a_new_file").into());
        }
        let write = self.project_writer(path.clone(), source.clone(), rows)?;
        let session = self.prefs.session;
        let task = cx.background_executor().spawn(async move { write() });
        self.save_pending = true;
        self.message = tr("drive.wait").into();
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |this, cx| {
                this.save_pending = false;
                cx.notify();
                if this.prefs.session != session {
                    return;
                }
                match result {
                    Ok(()) => {
                        this.nav.legacy = false;
                        this.project_setup = false;
                        this.message = tr("project_saved").into();
                        this.remember(path, cx);
                    }
                    Err(error) => {
                        this.dirty = true;
                        this.message = i18n::translate(&error).to_owned();
                    }
                }
            });
        })
        .detach();
        Ok(())
    }
    // Capture the same subtitle path and metadata that are being written to disk.
    pub(super) fn project_writer(
        &self,
        path: PathBuf,
        source: PathBuf,
        rows: Vec<Cue>,
    ) -> Result<impl FnOnce() -> Result<(), String> + Send + 'static + use<>, String> {
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("vssprj"))
        {
            return Err("*.vssprj".into());
        }
        if self.save_pending {
            return Err(tr("drive.wait").into());
        }
        let original = self.nav.legacy.then(|| self.nav.project.clone()).flatten();
        let row = self.current();
        let (start, span) = self.timeline.range(row.0, row.1);
        let filter = match self.filter {
            WaveFilter::Off => 0,
            WaveFilter::BassCut => 1,
            WaveFilter::Speech => 2,
            WaveFilter::Phone => 3,
        };
        let mut project = project_files::Project {
            legacy: false,
            media: self.media.clone(),
            subs: source,
            refs: self
                .references
                .each_ref()
                .map(|r| r.as_ref().map(|r| r.path.clone())),
            tc: self.tc,
            filter,
            track: self
                .audio
                .as_ref()
                .map(|_| self.track)
                .or(self.nav.requested_track),
            center: self.channels == Channels::Center,
            video: !self.video.hidden,
            show: [0, 1]
                .map(|i| self.references[i].is_some() && self.prefs.hidden & (1 << (4 + i)) == 0),
            order: Some(self.prefs.order),
            frames: Some(self.prefs.frames),
            border: Some(self.prefs.alternating),
            width: self.movie_width.map(|w| f32::from(w).round() as u32),
            range: Some((start, start + span)),
            narrator_footer: self.timeline.narrator_footer,
            focus: Some(self.timeline.cursor.unwrap_or(row.0 + (row.1 - row.0) / 2)),
            gain: self.gain,
            extra: if self.nav.project_extra.is_empty() {
                project_files::Project::extras("")
            } else {
                self.nav.project_extra.clone()
            },
        };
        if let Some((_, value)) = project.extra.iter_mut().find(|(k, _)| *k == "Dictionary") {
            *value = format!("{}.dic", self.prefs.dictionary.code);
        }
        let file = path;
        self.prepare_actors();
        let links = self.tm.links.clone();
        let slots = self.actor_slots.borrow().clone();
        let points = self.references.each_ref().map(|r| r.as_ref().map(|v| v.points.clone()).unwrap_or_default());
        let offsets = self.references.each_ref().map(|r| r.as_ref().map_or(0, |v| v.delay.ms));
        Ok(move || {
            let mut data = project.encode(&file);
            project_actors::append(&mut data, &rows, project.tc);
            slots.append(&mut data);
            reference_delay::append(&mut data, offsets);
            reference_tools::append(&mut data, &points);
            translation_memory::append(&mut data, &file, &links);
            save_project_file(&file, original.as_deref(), &data)
        })
    }
    pub fn open_project(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        self.project_request += 1;
        let request = self.project_request;
        let read_id = progress::ReadId::Project(request);
        self.begin_read(read_id, &path, progress::ReadOp::Project, cx);
        let session = self.prefs.session;
        let generation = self.generation;
        let file = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { Self::fetch_project(file) });
        cx.spawn_in(w, async move |weak, cx| {
            let result = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.end_read(read_id, cx);
                    if this.prefs.session != session
                        || this.project_request != request
                        || this.generation != generation
                    {
                        return;
                    }
                    match result {
                        Err(e) => {
                            this.message = e;
                            cx.notify()
                        }
                        Ok(contents) => {
                            let pending = std::cell::RefCell::new(Some(contents));
                            this.discard(w, cx, move |this, w, cx| {
                                if this.prefs.session != session
                                    || this.project_request != request
                                    || this.generation != generation
                                {
                                    return;
                                }
                                if let Some(data) = pending.take()
                                    && let Err(e) = this.install_project(path.clone(), data, w, cx)
                                {
                                    this.message = e;
                                    cx.notify()
                                }
                            });
                        }
                    }
                })
            });
        })
        .detach();
    }
    fn fetch_project(path: PathBuf) -> Result<ProjectContents, String> {
        let data = project_files::read_document(&path)?;
        let mut missing = Vec::new();
        let mut project = project_files::Project::parse_with_media(&path, &data, |file| {
            if matches!(file.try_exists(), Ok(false)) {
                missing.push(file.to_owned());
                return false;
            }
            true
        })?;
        let (source, originals) = project.read_tracks(&mut missing)?;
        let mut references = [None, None];
        let offsets = reference_delay::read(&data);
        for (i, p) in project.refs.iter().enumerate() {
            if let (Some(p), Some(text)) = (p, originals[i].as_ref()) {
                let mut rows = web::parse(p, text)?;
                rows.sort_by_key(|r| r.0);
                let mut delay = reference_delay::Delay::default();
                if offsets[i] != 0 {
                    delay.apply(&mut rows, reference_delay::Change::Set(offsets[i]));
                }
                references[i] = Some(project::Reference {
                    points: reference_tools::read(&data, i),
                    delay,
                    path: p.clone(),
                    rows,
                });
            }
        }
        Ok(ProjectContents {
            data,
            project,
            source,
            missing,
            references,
        })
    }
    fn install_project(
        &mut self,
        path: PathBuf,
        contents: ProjectContents,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let ProjectContents {
            data,
            project,
            source,
            missing,
            references,
        } = contents;
        let subs = project.subs;
        let tc = project.tc;
        let old_rate = self.streams.fps.take();
        let old = self.tc;
        self.tc = tc;
        if let Err(e) = self.install(
            source.as_deref().unwrap_or_default(),
            subs.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("ass")),
            subs.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            w,
            cx,
        ) {
            self.streams.fps = old_rate;
            self.tc = old;
            return Err(e);
        }
        if !project.legacy
        {
            project_actors::restore(&data, &mut self.rows, tc);
        }
        if !project.legacy {
            self.actor_slots.replace(actor_slots::Slots::restore(&data, self.ass.is_some()));
        }
        self.prepare_actors();
        self.prefs.document(source.map(|_| subs));
        let offsets = reference_delay::read(&data);
        for (i, reference) in references.iter().enumerate() {
            if reference.as_ref().is_some_and(|r| r.delay.ms != offsets[i]) {
                self.message = format!("{} #{} · {}", tr("original_vo"), i + 1, tr("reference.invalid"));
            }
        }
        self.references = references;
        self.video = Default::default();
        self.generation += 1;
        self.loading = false;
        self.streams = Default::default();
        self.timeline = Default::default();
        self.media = None;
        self.separated = None;
        self.audio = None;
        self.reset_voices();
        self.scenes = Default::default();
        self.jobs = Default::default();
        self.nav.legacy = project.legacy;
        self.nav.requested_track = None;
        self.nav.project_extra = project.extra;
        if let Some(dict) = self
            .nav
            .project_extra
            .iter()
            .find(|(k, _)| *k == "Dictionary")
            .and_then(|(_, v)| spelling::find(v))
        {
            if self.prefs.dictionary.code != dict.code {
                self.prefs.dictionary = dict;
                if self.prefs.spell {
                    self.load_spelling(cx);
                }
            }
        }
        self.prefs.order = project.order.unwrap_or(self.prefs.order);
        self.prefs.frames = project.frames.unwrap_or(self.prefs.frames);
        // SubtitleBorder is still exported for compatibility. The waveform
        // palette belongs to the user, including when reopening an old project.
        self.gain = project.gain;
        self.filter = [
            WaveFilter::Off,
            WaveFilter::BassCut,
            WaveFilter::Speech,
            WaveFilter::Phone,
        ][project.filter];
        self.channels = if project.center {
            Channels::Center
        } else {
            Channels::All
        };
        self.track = 0;
        if let Some(t) = project.focus.filter(|_| !self.rows.is_empty()) {
            self.index = self
                .rows
                .iter()
                .enumerate()
                .min_by_key(|(_, r)| t.abs_diff(t.clamp(r.0, r.1)))
                .map_or(0, |(i, _)| i);
            self.scroll
                .scroll_to_item(self.index, ScrollStrategy::Center);
        }
        self.load(w, cx);
        if let Some(p) = project.media {
            self.open_media_track(p, project.track, w, cx);
        }
        self.movie_width = project.width.map(|n| px(n as f32));
        self.video.hidden = !project.video;
        self.timeline.narrator_footer = project.narrator_footer;
        self.timeline.cursor = project.focus;
        self.video.edge = project.focus;
        if let Some((a, b)) = project.range {
            self.timeline.offset = Some(a);
            self.timeline.zoom = Some(b - a);
        }
        for (i, reference) in project.refs.into_iter().enumerate() {
            if reference.is_some() {
                let bit = 1 << (4 + i);
                if project.show[i] {
                    self.prefs.hidden &= !bit;
                } else {
                    self.prefs.hidden |= bit;
                }
            }
        }
        self.tm.links = translation_memory::links(&data, &path);
        self.remember(path, cx);
        self.reload_memory(cx);
        if !missing.is_empty() {
            let files = missing.iter().map(|p| p.display().to_string()).collect::<Vec<_>>();
            self.message = format!("{} • {}", tr("not_found"), files.join(" • "));
        }
        if project.legacy {
            let view = cx.weak_entity();
            w.open_alert_dialog(cx, move |a, _, cx| {
                let a = a.centered();
                let view = view.clone();
                a.confirm()
                    .title(centered(tr("legacy_visualsubsync_project")))
                    .description(centered(tr("save_a_copy_in_visualsubsync_rs_format")))
                    .footer(footer(tr("yes"), Some(tr("no")), cx))
                    .on_ok(move |_, w, cx| {
                        let _ = view.update(cx, |this, cx| this.pick_config("write", w, cx));
                        true
                    })
            });
        }
        cx.notify();
        Ok(())
    }
}

#[path = "dialog_axis.rs"]
mod dialog_axis;

pub(super) fn label_width(w: &Window, label: &'static str, em: f32) -> f32 {
    let line = w.text_system().shape_line(
        label.into(),
        px(em * f32::from(w.rem_size())),
        &[w.text_style().to_run(label.len())],
        None,
    );
    f32::from(line.width()).ceil()
}

pub(super) fn dialog_width(w: &Window, minimum: f32, required: f32) -> Pixels {
    px(minimum
        .max(required)
        .min((f32::from(w.viewport_size().width) - 42.).max(240.)))
}

#[derive(Clone, Copy)]
struct DialogDrag {
    saved: [f32; 2],
    origin: Point<Pixels>,
    size: [f32; 2],
    center: [f32; 2],
    room: [f32; 2],
    edges: [i8; 2],
}

#[derive(Default)]
struct DialogCache(std::collections::HashMap<PathBuf, String>);
impl Global for DialogCache {}

fn geometry(saved: &str, initial: [f32; 2]) -> [f32; 4] {
    if let Ok(rect) = serde_json::from_str::<[f32; 4]>(saved) {
        return rect;
    }
    let [width, height] = serde_json::from_str::<[f32; 2]>(saved)
        .ok()
        .or_else(|| {
            saved
                .trim()
                .parse::<i32>()
                .ok()
                .map(|n| initial.map(|x| x + 64. * n.clamp(-1, 6) as f32))
        })
        .unwrap_or(initial);
    [width, height, 0., 0.]
}

#[cfg(test)]
mod geometry_tests {
    #[test]
    fn dialog_geometry_versions() {
        let initial = [500., 350.];
        assert_eq!(
            super::geometry("[600,400,-5,9]", initial),
            [600., 400., -5., 9.]
        );
        assert_eq!(super::geometry("[600,400]", initial), [600., 400., 0., 0.]);
        assert_eq!(super::geometry("2", initial), [628., 478., 0., 0.]);
        assert_eq!(super::geometry("bad", initial), [500., 350., 0., 0.]);
    }
}

#[derive(Clone)]
pub(super) struct DialogSize {
    path: PathBuf,
    size: Rc<std::cell::Cell<[f32; 2]>>,
    offset: Rc<std::cell::Cell<Point<Pixels>>>,
    drag: Rc<std::cell::Cell<Option<DialogDrag>>>,
    min: [f32; 2],
    margin: f32,
}
impl DialogSize {
    pub fn new(key: &str, initial: [f32; 2], min: [f32; 2], margin: f32, cx: &mut App) -> Self {
        let path = speakers::home().join(key);
        let cached = cx.default_global::<DialogCache>().0.get(&path).cloned();
        let [width, height, x, y] = geometry(cached.as_deref().unwrap_or_default(), initial);
        let dialog = Self {
            path: path.clone(),
            size: Rc::new(std::cell::Cell::new([width, height])),
            offset: Rc::new(std::cell::Cell::new(point(px(x), px(y)))),
            drag: Default::default(),
            min,
            margin,
        };
        if cached.is_none() && !cfg!(test) {
            let pending = dialog.clone();
            let task = cx.background_executor().spawn(async move {
                let saved = fs::read_to_string(&path).unwrap_or_default();
                (path, saved)
            });
            cx.spawn(async move |cx| {
                let (path, saved) = task.await;
                cx.update(|cx| {
                    // A drag completed during the read takes precedence over the disk.
                    let saved = cx
                        .default_global::<DialogCache>()
                        .0
                        .entry(path)
                        .or_insert(saved);
                    if pending.drag.get().is_none() {
                        let [width, height, x, y] = geometry(saved, initial);
                        pending.size.set([width, height]);
                        pending.offset.set(point(px(x), px(y)));
                        cx.refresh_windows();
                    }
                });
            })
            .detach();
        }
        dialog
    }
    fn clamp(&self, [x, y]: [f32; 2], w: &Window) -> [f32; 2] {
        [
            f32::from(dialog_width(w, self.min[0], x)),
            y.max(self.min[1])
                .min((f32::from(w.viewport_size().height) - self.margin).max(100.)),
        ]
    }
    // A translated label may require more space than the saved user size.
    // Keep the extra width temporary so shorter translations can shrink again.
    pub fn fit_width(&self, required: f32) -> Self {
        let mut fitted = self.clone();
        fitted.min[0] = fitted.min[0].max(required.ceil());
        fitted
    }
    pub fn dimensions(&self, w: &Window) -> [f32; 2] {
        self.clamp(self.size.get(), w)
    }
    pub fn offset(&self) -> Point<Pixels> {
        self.offset.get()
    }
    pub fn handles(&self) -> Div {
        let monitor = self.clone();
        let bounds = Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let mut layer = div().absolute().inset_0().child(
            canvas(
                |_, _, _| (),
                move |rect, _, w, _| {
                    measured.set(rect);
                    let motion = monitor.clone();
                    w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                        if !phase.capture() {
                            return;
                        }
                        let Some(drag) = motion.drag.get() else {
                            return;
                        };
                        if e.pressed_button != Some(MouseButton::Left) {
                            motion.finish(cx);
                            return;
                        }
                        let delta = e.position - drag.origin;
                        let adjust = |i: usize, d: Pixels| {
                            dialog_axis::adjust(
                                drag.size[i],
                                motion.min[i],
                                drag.center[i],
                                drag.room[i],
                                d.into(),
                                drag.edges[i],
                                drag.edges == [0, 0],
                            )
                        };
                        let (width, x) = adjust(0, delta.x);
                        let (height, y) = adjust(1, delta.y);
                        let size = motion.clamp([width, height], w);
                        // Respect the content size cap without shifting the fixed edge.
                        let x = x + (size[0] - width) * drag.edges[0] as f32 / 2.;
                        let y = y + (size[1] - height) * drag.edges[1] as f32 / 2.;
                        let mut saved = drag.saved;
                        for axis in 0..2 {
                            if drag.edges[axis] != 0 && size[axis] != drag.size[axis] {
                                saved[axis] = size[axis];
                            }
                        }
                        motion.size.set(saved);
                        motion.offset.set(point(px(x), px(y)));
                        cx.stop_propagation();
                        w.refresh();
                    });
                    w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                        if phase.capture()
                            && e.button == MouseButton::Left
                            && monitor.drag.get().is_some()
                        {
                            monitor.finish(cx);
                            cx.stop_propagation();
                            w.refresh();
                        }
                    });
                },
            )
            .size_full(),
        );
        let horizontal = || {
            div()
                .left(px(14.))
                .right(px(14.))
                .h(px(6.))
                .cursor(CursorStyle::ResizeUpDown)
        };
        let vertical = || {
            div()
                .top(px(14.))
                .bottom(px(14.))
                .w(px(6.))
                .cursor(CursorStyle::ResizeLeftRight)
        };
        let corner = |reverse| {
            div().size(px(14.)).cursor(if reverse {
                CursorStyle::ResizeUpRightDownLeft
            } else {
                CursorStyle::ResizeUpLeftDownRight
            })
        };
        for (axis, (edges, handle)) in [
            ([1, 0], vertical().right_0()),
            ([0, 1], horizontal().bottom_0()),
            (
                [1, 1],
                // Do not use a font glyph here: its baseline can fall outside
                // the 14 px hit target. Keep the whole corner draggable.
                corner(false)
                    .bottom_0()
                    .right_0()
                    .overflow_hidden()
                    .children(
                        [(5., 5.), (5., 8.), (8., 5.), (5., 11.), (8., 8.), (11., 5.)].map(
                            |(x, y)| {
                                div()
                                    .absolute()
                                    .right(px(x))
                                    .bottom(px(y))
                                    .size(px(2.))
                                    .rounded_full()
                                    .bg(rgb(0x90969f))
                            },
                        ),
                    ),
            ),
            ([-1, 0], vertical().left_0()),
            ([0, -1], horizontal().top_0()),
            ([-1, -1], corner(false).top_0().left_0()),
            ([1, -1], corner(true).top_0().right_0()),
            ([-1, 1], corner(true).bottom_0().left_0()),
            (
                [0, 0],
                div()
                    .left(px(14.))
                    .right(px(44.))
                    .top(px(6.))
                    .h(px(30.))
                    .cursor(CursorStyle::OpenHand),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let state = self.clone();
            let bounds = bounds.clone();
            layer = layer.child(
                handle
                    .absolute()
                    .id(("resize-dialog", axis))
                    .test_support()
                    .on_mouse_down(MouseButton::Left, move |e, w, cx| {
                        let rect = bounds.get();
                        let view = w.viewport_size();
                        let margin = cx.theme().spacing_tokens().lg;
                        let center = rect.center();
                        state.drag.set(Some(DialogDrag {
                            origin: e.position,
                            saved: state.size.get(),
                            size: state.dimensions(w),
                            edges,
                            center: [
                                (center.x - view.width / 2.).into(),
                                (center.y - view.height / 2.).into(),
                            ],
                            room: [
                                ((view.width - rect.size.width) / 2. - margin).into(),
                                ((view.height - rect.size.height) / 2. - margin).into(),
                            ],
                        }));
                        cx.stop_propagation();
                    }),
            );
        }
        layer
    }
    fn finish(&self, cx: &mut App) {
        if self.drag.take().is_none() || cfg!(test) {
            return;
        }
        let data = serde_json::to_string(&[
            self.size.get()[0],
            self.size.get()[1],
            self.offset().x.into(),
            self.offset().y.into(),
        ])
        .unwrap();
        cx.default_global::<DialogCache>()
            .0
            .insert(self.path.clone(), data.clone());
        preferences::save_geometry(self.path.clone(), data, cx);
    }
}

struct ProjectContents {
    data: String,
    project: project_files::Project,
    source: Option<String>,
    missing: Vec<PathBuf>,
    references: [Option<project::Reference>; 2],
}
