use super::*;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use std::{io::Write, path::Path, time::Duration};
pub const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [1, 0, 2],
    [1, 2, 0],
    [0, 2, 1],
    [2, 0, 1],
    [2, 1, 0],
];
const LABELS: [&str; 6] = [
    "video_list_editor",
    "list_video_editor",
    "list_editor_video",
    "video_editor_list",
    "editor_video_list",
    "editor_list_video",
];
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SubtitleRules {
    pub text: String,
    pub duration: u64,
    pub min_ms: u64,
    pub max_ms: u64,
    pub max_cps: u64,
    pub max_line: u64,
    pub max_wpm: u64,
    pub min_gap: u64,
    pub netflix: bool,
    pub nf_language: String,
    pub nf_children: bool,
    pub nf_sdh: bool,
}

impl Default for SubtitleRules {
    fn default() -> Self {
        Self {
            text: String::new(),
            duration: 2000,
            min_ms: 0,
            max_ms: 0,
            max_cps: 0,
            max_line: 0,
            max_wpm: 0,
            min_gap: 0,
            netflix: false,
            nf_language: String::new(),
            nf_children: false,
            nf_sdh: false,
        }
    }
}

impl SubtitleRules {
    fn migrate_text(&mut self, explicit: bool) {
        if !explicit && matches!(self.text.trim(), "Nowy napis" | "New subtitle") {
            self.text.clear();
        }
    }

    pub fn guide(&self, dictionary: &str) -> Option<&'static crate::nf::guides::Guide> {
        if !self.netflix { return None; }
        crate::nf::guides::find(if self.nf_language.is_empty() { dictionary } else { &self.nf_language })
    }

    pub fn limits(&self, dictionary: &str) -> crate::nf::guides::Limits {
        self.guide(dictionary).map_or(crate::nf::guides::Limits {
            max: if self.netflix { crate::nf::guides::MAX_MS } else { self.max_ms },
            cps: self.max_cps,
            line: self.max_line,
        }, |g| g.limits(self.nf_children, self.nf_sdh))
    }


    pub fn timing(&self, rate: Option<(u64, u64)>) -> Option<crate::nf::Timing> {
        self.netflix.then(|| crate::nf::Timing::new(rate))
    }

    pub fn gap_ms(&self, rate: Option<(u64, u64)>) -> u64 {
        self.timing(rate).map_or(self.min_gap, |nf| nf.gap_floor_ms())
    }

    pub fn valid(&self) -> bool {
        (1..=60000).contains(&self.duration)
            && self.min_ms <= 60000
            && self.max_ms <= 60000
            && (self.max_ms == 0 || self.min_ms <= self.max_ms)
            && self.max_cps <= 999
            && self.max_line <= 999
            && self.max_wpm <= 999
            && self.min_gap <= 60000
            && !self.text.contains(['\n', '\r'])
    }

    pub fn duration_warning(&self, ms: u64) -> bool {
        ms < self.min_ms || (self.max_ms != 0 && ms > self.max_ms)
    }
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct WaveOptions {
    pub colors: WaveColors,
    pub captions: bool,
    pub reference: bool,
    pub swap: bool,
    pub tags: bool,
    pub font_px: u32,
    pub snap_scene: bool,
    pub prevent_overlap: bool,
    pub invert_wheel: bool,
    pub grid: bool,
    pub zones: bool,
    pub silent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct WaveColors {
    pub wave: u32,
    pub background: u32,
    pub cursor: u32,
    pub scene: u32,
    pub first: u32,
    pub second: u32,
    pub reference: u32,
    pub active: u32,
    pub inactive: u32,
}
impl Default for WaveColors {
    fn default() -> Self {
        Self {
            wave: 0x47e7ac,
            background: 0x090c10,
            cursor: 0xffff00,
            scene: 0xffc936,
            first: 0xff5264,
            second: 0x449aff,
            reference: 0xc0c0c0,
            active: 0x132442,
            inactive: 0x838894,
        }
    }
}

impl Default for WaveOptions {
    fn default() -> Self {
        Self {
            colors: WaveColors::default(),
            captions: true,
            reference: true,
            swap: false,
            tags: false,
            font_px: 16,
            snap_scene: false,
            prevent_overlap: false,
            invert_wheel: false,
            grid: true,
            zones: true,
            silent: false,
        }
    }
}

#[derive(Default)]
pub struct Prefs {
    pub js: plugin_settings::Options,
    pub external_params: plugin_params::Params,
    pub plugins: std::collections::BTreeSet<String>,
    pub wave: WaveOptions,
    pub favorites: std::collections::BTreeMap<String, search::Favorite>,
    pub rules: SubtitleRules,
    pub editor_widths: [[f32; 3]; 2],
    pub line_counts: bool,
    pub fonts: [String; 2],
    pub sizes: [u32; 2],
    pub dictionary: spelling::Dictionary,
    pub ignore: u8,
    pub check_square: bool,
    pub spell: bool,
    pub symspell: bool,
    pub markers: String,
    pub wave_vo2: bool,
    pub hide_speaker_bars: bool,
    pub voice_over: bool,
    pub light: bool,
    pub theme_name: String,
    pub language: i18n::Language,
    pub recent: Vec<PathBuf>,
    pub shortcut_presets:
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    pub shortcuts: std::collections::BTreeMap<String, String>,
    pub frames: bool,
    pub hidden: u32,
    pub columns: columns::Columns,
    pub sc_offsets: [u64; 3],
    pub sc_frames: [Option<u64>; 3],
    pub toolbar_order: Option<Vec<&'static str>>,
    pub toolbar_hidden: std::collections::BTreeSet<String>,
    pub alternating: bool,
    pub scrub: Option<u64>,
    pub order: usize,
    pub notify_release: bool,
    pub auto_download: bool,
    pub whisper_device: crate::whisper_device::Device,
    pub reopen: bool,
    pub timing_space: u8,
    pub wheel: [usize; 3],
    pub minutes: u64,
    pub backup: bool,
    pub on_play: bool,
    pub help_seen: bool,
    pub source: Option<PathBuf>,
    pub last: Option<PathBuf>,
    pub panel: bool,
    pub cinema: bool,
    pub paused: Option<u64>,
    pub was_full: bool,
    pub installing: bool,
    epoch: u64,
    pub(super) session: usize,
    previous: String,
    revision: u64,
    writes: std::sync::Arc<std::sync::Mutex<u64>>,
}
fn settings() -> PathBuf {
    speakers::home().join("settings.json")
}
pub fn write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(body)?;
    tmp.flush()?;
    tmp.persist(path)?;
    Ok(())
}
#[derive(Default)]
pub struct StartupSettings {
    settings: Option<serde_json::Value>,
    external_params: plugin_params::Params,
}

impl StartupSettings {
    pub fn read() -> Self {
        Self {
            settings: fs::read(settings())
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok()),
            external_params: plugin_params::load(&speakers::home().join("jsplugin/params.json")),
        }
    }
}

impl Prefs {
    pub fn from_settings(input: StartupSettings) -> Self {
        let mut p = Self {
            external_params: input.external_params,
            plugins: plugins::defaults(),
            shortcuts: keys::preset(0),
            editor_widths: editor_widths::EQUAL,
            line_counts: true,
            fonts: ["Segoe UI".into(), "Segoe UI".into()],
            sizes: [18, 14],
            ignore: metrics::ALL,
            symspell: true,
            markers: split::MARKERS.into(),
            sc_offsets: [130, 130, 250],
            wheel: [0, 1, 2],
            backup: true,
            alternating: true,
            ..Default::default()
        };
        if let Some(v) = input.settings {
            if let Ok(enabled) = serde_json::from_value(v["js_plugins"].clone()) {
                p.plugins = enabled;
            }
            p.js = serde_json::from_value(v["js_options"].clone()).unwrap_or_default();
            p.line_counts = v["line_counts"].as_bool().unwrap_or(true);
            if let Some(widths) = serde_json::from_value(v["editor_widths"].clone())
                .ok()
                .filter(editor_widths::valid)
            {
                p.editor_widths = widths;
            }
            p.dictionary = v["dictionary"]
                .as_str()
                .and_then(spelling::find)
                .unwrap_or_default();
            p.ignore = v["ignore_brackets"]
                .as_u64()
                .filter(|n| *n <= 7)
                .unwrap_or(7) as u8;
            p.check_square = v["check_square"].as_bool().unwrap_or(false);
            p.spell = v["spell"].as_bool().unwrap_or(false);
            p.symspell = v["symspell"].as_bool().unwrap_or(true);
            for i in 0..2 {
                if let Some(f) = v["fonts"][i].as_str().filter(|s| !s.trim().is_empty()) {
                    p.fonts[i] = f.into();
                }
                if let Some(n) = v["sizes"][i].as_u64() {
                    p.sizes[i] = n.clamp(10, 32) as u32;
                }
            }
            if let Some(markers) = v["dialog_markers"].as_str() {
                p.markers = markers.to_owned()
            }
            p.wave_vo2 = v["wave_vo2"] == true;
            p.hide_speaker_bars = v["hide_speaker_bars"] == true;
            p.voice_over = v["voice_over"] == true;
            p.light = v["light"] == true;
            p.theme_name = v["theme"].as_str().unwrap_or_default().into();
            p.language = serde_json::from_value(v["language"].clone()).unwrap_or_default();
            p.recent = serde_json::from_value(v["recent"].clone()).unwrap_or_default();
            p.recent.truncate(8);
            if let Ok(mut rules) = serde_json::from_value::<SubtitleRules>(v["subtitle_rules"].clone())
                && rules.valid()
            {
                rules.migrate_text(v["explicit_subtitle_text"] == true);
                p.rules = rules;
            }
            p.favorites = serde_json::from_value(v["search_favorites"].clone()).unwrap_or_default();
            p.wave = serde_json::from_value(v["wave_options"].clone()).unwrap_or_default();
            p.wave.font_px = p.wave.font_px.clamp(10, 32);
            p.timing_space = v["timing_space"]
                .as_u64()
                .filter(|n| *n <= 2)
                .unwrap_or_default() as u8;
            p.notify_release = v["notify_release"] == true;
            p.whisper_device = serde_json::from_value(v["whisper_device"].clone()).unwrap_or_default();
            p.auto_download = v["auto_download"] == true;
            p.reopen = v["reopen"] == true;
            if let Ok(wheel) = serde_json::from_value::<[usize; 3]>(v["wheel"].clone())
                && [0, 1, 2].iter().all(|i| wheel.contains(i))
            {
                p.wheel = wheel;
            }
            p.minutes = v["minutes"].as_u64().unwrap_or_default().min(120);
            p.alternating = v["alternating"] != false;
            p.frames = v["frames"] == true;
            p.shortcut_presets =
                serde_json::from_value(v["shortcut_presets"].clone()).unwrap_or_default();
            p.shortcuts = serde_json::from_value(v["shortcuts"].clone()).unwrap_or_default();
            if v["shortcut_modes"] != true {
                for (id, key) in p.shortcuts.clone() {
                    for mode in ["timing", "edit"] {
                        p.shortcuts.insert(format!("{mode}:{id}"), key.clone());
                    }
                }
            }
            if let Ok(mut layout) = serde_json::from_value::<columns::Columns>(v["columns"].clone())
                && layout.valid()
            {
                layout.migrate();
                p.columns = layout;
            }
            p.hidden = (v["hidden"].as_u64().unwrap_or_default() as u32) & columns::MASK;
            if let Ok(offsets) = serde_json::from_value::<[u64; 3]>(v["sc_offsets"].clone()) {
                p.sc_offsets = offsets.map(|n| n.min(60000));
            }
            if let Ok(frames) = serde_json::from_value::<[Option<u64>; 3]>(v["sc_frames"].clone()) {
                p.sc_frames = frames.map(|x| x.filter(|&n| n <= 60000));
            }
            p.toolbar_order = serde_json::from_value::<Vec<String>>(v["toolbar_order"].clone())
                .ok()
                .map(|ids| toolbar::restore_order(&ids));
            p.toolbar_hidden =
                serde_json::from_value(v["toolbar_hidden"].clone()).unwrap_or_default();
            // The merged control stays visible if either legacy button was visible.
            if v.get("combined_play").is_none() && !p.toolbar_hidden.remove("pause") {
                p.toolbar_hidden.remove("play");
            }
            p.order = v["order"].as_u64().unwrap_or_default().min(5) as usize;
            p.backup = v["backup"] != false;
            p.on_play = v["play"] == true;
            p.help_seen = v["guide"] == true;
        }
        p
    }
    fn snapshot_settings(&self) -> serde_json::Value {
        let mut settings_json = serde_json::json!({
            "js_options": &self.js,
            "js_plugins": &self.plugins,
            "columns": &self.columns,
            "editor_widths": self.editor_widths,
            "line_counts": self.line_counts,
            "timing_space": self.timing_space,
            "wave_options": self.wave,
            "search_favorites": self.favorites,
            "subtitle_rules": self.rules,
            "explicit_subtitle_text": true,
            "wheel": self.wheel,
            "reopen": self.reopen,
            "check_square": self.check_square,
            "dictionary": self.dictionary.code,
            "ignore_brackets": self.ignore,
            "spell": self.spell,
            "symspell": self.symspell,
            "fonts": self.fonts,
            "sizes": self.sizes,
            "sc_frames": self.sc_frames,
            "sc_offsets": self.sc_offsets,
            "combined_play": true,
            "dialog_markers": self.markers,
            "language": self.language,
            "wave_vo2": self.wave_vo2,
            "hide_speaker_bars": self.hide_speaker_bars,
            "voice_over": self.voice_over,
            "light": self.light,
            "theme": self.theme_name,
            "recent": self.recent,
            "alternating": self.alternating,
            "hidden": self.hidden,
            "shortcut_modes": true,
            "shortcut_presets": self.shortcut_presets,
            "shortcuts": self.shortcuts,
            "frames": self.frames,
            "order": self.order,
            "minutes": self.minutes,
            "backup": self.backup,
            "play": self.on_play,
            "guide": self.help_seen,
        });
        settings_json["notify_release"] = self.notify_release.into();
        settings_json["whisper_device"] = serde_json::json!(self.whisper_device);
        settings_json["auto_download"] = self.auto_download.into();
        settings_json["toolbar_hidden"] = serde_json::json!(self.toolbar_hidden);
        settings_json["toolbar_order"] = serde_json::json!(self.toolbar_order);
        settings_json
    }
    pub fn document(&mut self, path: Option<PathBuf>) {
        self.source = path;
        self.previous.clear();
        self.session += 1;
        self.last = None;
    }
    fn recovery(&self, ext: &str) -> PathBuf {
        if let Some(src) = &self.source {
            let mut name = src.file_name().unwrap_or_default().to_os_string();
            name.push(format!(".autosave.{ext}"));
            src.with_file_name(name)
        } else {
            speakers::home().join("Recovery").join(format!(
                "{}-{}-{}.{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
                self.session,
                ext
            ))
        }
    }
}
struct Snapshot {
    path: PathBuf,
    data: String,
    originals: Vec<PathBuf>,
    session: usize,
    revision: u64,
    writes: std::sync::Arc<std::sync::Mutex<u64>>,
}
impl Snapshot {
    fn save(&self) -> Result<(), String> {
        // Serialize timer and pre-play saves even when the HDD spins up slowly.
        let mut latest = self.writes.lock().map_err(|_| "could_not_lock_the_autosave_file")?;
        if *latest > self.revision {
            return Ok(());
        }
        *latest = self.revision;
        if self.originals.iter().any(|r| {
            r == &self.path
                || self
                    .path
                    .canonicalize()
                    .is_ok_and(|p| r.canonicalize().ok() == Some(p))
        }) {
            return Err("the_backup_path_points_to_the_original_file".into());
        }
        fs::create_dir_all(self.path.parent().unwrap())
            .and_then(|_| write(&self.path, self.data.as_bytes()))
            .map_err(|e| e.to_string())
    }
}
impl Editor {
    fn snapshot(&mut self, cx: &App) -> Result<Option<Snapshot>, String> {
        let draft = self.draft(cx)?;
        if !self.dirty && draft == *self.current() {
            return Ok(None);
        }
        let mut rows = self.rows.clone();
        if let Some(row) = rows.get_mut(self.index) {
            *row = draft;
        }
        project::shift(&mut rows, self.tc, 0)?;
        let data = with_bom(&match &self.ass {
            Some(doc) => doc.encode(&rows),
            None => web::encode(self.subtitle_ext(), &rows)?,
        });
        let path = self
            .prefs
            .last
            .clone()
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(self.subtitle_ext()))
            .unwrap_or_else(|| self.prefs.recovery(self.subtitle_ext()));
        if self.prefs.previous == data && self.prefs.last.as_ref() == Some(&path) {
            return Ok(None);
        }
        self.prefs.revision += 1;
        self.prefs.previous.clear();
        Ok(Some(Snapshot {
            path,
            data,
            session: self.prefs.session,
            revision: self.prefs.revision,
            writes: self.prefs.writes.clone(),
            originals: self
                .references
                .iter()
                .flatten()
                .map(|r| r.path.clone())
                .collect(),
        }))
    }
    fn saved(&mut self, s: Snapshot) {
        self.message = format!("{} • {}", tr("status.autosave"), s.path.display());
        self.prefs.previous = s.data;
        self.prefs.last = Some(s.path);
    }
    #[cfg(test)]
    pub fn autosave(&mut self, cx: &App) -> Result<(), String> {
        if let Some(s) = self.snapshot(cx)? {
            s.save()?;
            self.saved(s)
        }
        Ok(())
    }
    pub fn scheduled_save(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(s) = self.snapshot(cx)? else {
            return Ok(());
        };
        let task = cx.background_executor().spawn(async move {
            let result = s.save();
            (s, result)
        });
        cx.spawn(async move |weak, cx| {
            let (s, result) = task.await;
            let _ = weak.update(cx, |this, cx| {
                if this.prefs.session != s.session || this.prefs.revision != s.revision {
                    return;
                }
                match result {
                    Ok(()) => this.saved(s),
                    Err(e) => this.message = format!("{} • {}", tr("autosave_skipped"), i18n::message(&e)),
                }
                cx.notify()
            });
        })
        .detach();
        Ok(())
    }
    pub fn schedule(&mut self, cx: &mut Context<Self>) {
        self.prefs.epoch += 1;
        let epoch = self.prefs.epoch;
        let minutes = self.prefs.minutes;
        if minutes == 0 {
            return;
        }
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(minutes * 60))
                    .await;
                if !matches!(
                    weak.update(cx, |this, cx| {
                        if this.prefs.epoch != epoch {
                            return false;
                        }
                        if !this.dialog && !this.prefs.cinema {
                            if let Err(e) = this.scheduled_save(cx) {
                                this.message = format!("{} • {}", tr("autosave_skipped"), i18n::message(&e));
                                cx.notify()
                            }
                        }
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
    pub fn wave_settings(&self, w: &mut Window, cx: &mut Context<Self>) {
        let rate = self.streams.fps.map(|r| r.ratio());
        let fallback = self.prefs.sc_offsets;
        let frames = self.prefs.sc_frames;
        let units = std::rc::Rc::new(std::cell::Cell::new(frames.map(|n| n.is_some())));
        let inputs = [0, 1, 2].map(|i| {
            cx.new(|cx| {
                InputState::new(w, cx).default_value(frames[i].unwrap_or(fallback[i]).to_string())
            })
        });
        let view = cx.weak_entity();
        w.open_dialog(cx, move |d, w, cx| {
            let d = d.centered();
            let unit_width = (commands::label_width(w, tr("frames"), 0.875) + 32.).max(76.);
            let mut widest = 0_f32;
            let mut fields = div().flex().flex_col().gap_2();
            for (i, (input, label)) in inputs
                .iter()
                .zip([
                    "start_before_scene_change",
                    "stop_after_scene_change",
                    "filter_inside_subtitle",
                ])
                .enumerate()
            {
                widest = widest.max(commands::label_width(w, tr(label), 1.));
                let mode = units.clone();
                let field = input.clone();
                let button = ui_button(("sc-units", i), cx)
                    .w(px(unit_width))
                    .label(if mode.get()[i] { tr("frames") } else { "ms" })
                    .on_click(move |_, w, cx| {
                        let mut flags = mode.get();
                        let Ok(n) = field.read(cx).value().trim().parse::<u64>() else {
                            return;
                        };
                        if n > 60000 {
                            return;
                        }
                        if let Some(rate) = rate {
                            let value = wave_mouse::convert_offset(n, !flags[i], rate);
                            field.update(cx, |field, cx| field.set_value(value.to_string(), w, cx));
                        }
                        flags[i] = !flags[i];
                        mode.set(flags);
                        w.refresh();
                    });
                fields = fields.child(
                    bar()
                        .w_full()
                        .child(div().flex_1().child(tr(label)))
                        .child(
                            div()
                                .w(px(100.))
                                .child(Input::new(input).aria_label(tr(label))),
                        )
                        .child(button),
                );
            }
            let units = units.clone();
            let inputs = inputs.clone();
            let view = view.clone();
            d.w(commands::dialog_width(w, 500., widest + unit_width + 164.))
                .title(commands::centered(tr("scene_change_safety_zone_offsets")))
                .child(fields)
                .child(div().text_xs().child(tr(
                    "click_a_unit_to_change_it_set_filter",
                )))
                .footer(commands::footer("OK", Some(tr("cancel")), cx))
                .on_ok(move |_, _, cx| {
                    let values = inputs.each_ref().map(|input| {
                        input
                            .read(cx)
                            .value()
                            .trim()
                            .parse::<u64>()
                            .ok()
                            .filter(|n| *n <= 60000)
                    });
                    let [Some(a), Some(b), Some(c)] = values else {
                        return false;
                    };
                    let _ = view.update(cx, |this, cx| {
                        let values = [a, b, c];
                        this.prefs.sc_frames =
                            [0, 1, 2].map(|i| units.get()[i].then_some(values[i]));
                        let ms = [0, 1, 2].map(|i| {
                            if units.get()[i] {
                                fallback[i]
                            } else {
                                values[i]
                            }
                        });
                        this.prefs.sc_offsets =
                            wave_mouse::offsets_ms(ms, this.prefs.sc_frames, rate);
                        this.persist_settings(cx);
                    });
                    true
                })
        });
        cx.notify();
    }
    fn clean_files(
        &self,
        kind: cleanup::Kind,
        title: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use cleanup::Kind;
        let source = match kind {
            Kind::Wave => self.media.as_ref(),
            _ => self.prefs.source.as_ref(),
        };
        let dir = if kind == Kind::Recovery {
            speakers::home().join("Recovery")
        } else {
            let Some(path) = source.and_then(|p| p.parent()) else {
                return;
            };
            path.to_owned()
        };
        let media = source
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let protected = self
            .references
            .iter()
            .flatten()
            .map(|r| &r.path)
            .chain(self.prefs.source.iter())
            .chain(self.media.iter())
            .chain(self.prefs.last.iter())
            .filter_map(|p| p.canonicalize().ok())
            .collect::<Vec<_>>();
        let result = cleanup::scan(&dir, kind, media, &protected);
        let v = cx.weak_entity();
        w.open_dialog(cx, move |d, _, cx| {
            let d = d
                .centered()
                .title(commands::centered(title))
                .child(commands::centered(dir.display().to_string()));
            let files = match &result {
                Err(e) => return d.child(commands::centered(e.to_string())),
                Ok(files) if files.is_empty() => {
                    return d.child(commands::centered(tr("no_files_to_delete")));
                }
                Ok(files) => files.clone(),
            };
            let v = v.clone();
            let size = files.iter().map(|f| f.bytes).sum::<u64>();
            d.child(commands::centered(format!(
                "{} • {} • {:.2} MiB",
                tr("permanently_delete_files"),
                files.len(),
                size as f64 / 1048576.
            )))
            .footer(commands::footer(tr("delete_2"), Some(tr("cancel")), cx))
            .on_ok(move |_, _, cx| {
                let _ = v.update(cx, |this, cx| {
                    let removed = files.iter().filter(|f| f.remove()).count();
                    this.message = i18n::counted("files_deleted", removed)
                        .replace("{total}", &files.len().to_string());
                    cx.notify();
                });
                true
            })
        });
    }
    pub fn settings_menu(
        &self,
        mut m: PopupMenu,
        window: &mut Window,
        ctx: &mut Context<PopupMenu>,
        view: WeakEntity<Editor>,
    ) -> PopupMenu {
        let prefs = view.clone();
        let v = view.clone();
        let order = self.prefs.order;
        m = m
            .item(
                PopupMenuItem::new(tr("preferences")).on_click(move |_, w, cx| {
                    let _ = prefs.update(cx, |this, cx| this.preferences_panel(w, cx));
                }),
            )
            .item(
                PopupMenuItem::new(tr("keyboard_shortcuts")).on_click(move |_, w, cx| {
                    let _ = v.update(cx, |this, cx| {
                        this.stop();
                        this.preferences_at(3, w, cx);
                        cx.notify()
                    });
                }),
            )
            .separator();
        let target = view.clone();
        let dictionary = self.prefs.dictionary;
        let polish = self.prefs.language == i18n::Language::Pl;
        let check_square = self.prefs.check_square;
        let spell = self.prefs.spell;
        let sym = self.prefs.symspell;
        m = m.submenu(
            tr("spell_checking"),
            window,
            ctx,
            move |mut menu, w, cx| {
                let v = target.clone();
                menu = menu.submenu(
                    format!("{} • {}", tr("dictionary_language"), dictionary.code),
                    w,
                    cx,
                    move |mut m, _, _| {
                        let name = |d: spelling::Dictionary| if polish { d.polish } else { d.name };
                        let mut catalog = spelling::catalog().collect::<Vec<_>>();
                        catalog.sort_by_key(|d| name(*d));
                        for d in catalog {
                            let v = v.clone();
                            m = m.item(
                                PopupMenuItem::new(name(d))
                                    .checked(dictionary.code == d.code)
                                    .on_click(move |_, _, cx| {
                                        let _ = v.update(cx, |this, cx| {
                                            this.prefs.dictionary = d;
                                            this.prefs.spell = true;
                                            this.persist_settings(cx);
                                            this.load_spelling(cx);
                                        });
                                    }),
                            );
                        }
                        m.scrollable(true).max_h(px(420.))
                    },
                );
                for (extra, label, checked) in [
                    (false, "Hunspell", spell),
                    (
                        true,
                        tr("extra_symspell_suggestions"),
                        sym && dictionary.has_frequency(),
                    ),
                ] {
                    let target = target.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .checked(checked)
                            .disabled(extra && (!spell || !dictionary.has_frequency()))
                            .on_click(move |_, _, cx| {
                                let _ = target.update(cx, |this, cx| {
                                    if extra {
                                        this.prefs.symspell = !checked;
                                    } else {
                                        this.prefs.spell = !checked;
                                    }
                                    this.persist_settings(cx);
                                    this.load_spelling(cx);
                                });
                            }),
                    );
                }
                let target = target.clone();
                menu.item(
                    PopupMenuItem::new(tr("check_text_in"))
                        .checked(check_square)
                        .on_click(move |_, _, cx| {
                            let _ = target.update(cx, |this, cx| {
                                this.prefs.check_square = !check_square;
                                this.persist_settings(cx);
                                if this.prefs.spell {
                                    this.load_spelling(cx);
                                }
                            });
                        }),
                )
            },
        );
        let target = view.clone();
        let subs = self.prefs.source.is_some();
        let media = self.media.is_some();
        m = m.submenu(
            tr("file_cleanup"),
            window,
            ctx,
            move |mut m, _, _| {
                use cleanup::Kind;
                for (kind, title, enabled) in [
                    (Kind::Recovery, tr("previous_recovery_files"), true),
                    (Kind::Backup, tr("backups_in_subtitle_folder_bak"), subs),
                    (Kind::Autosave, tr("autosaves_in_subtitle_folder"), subs),
                    (
                        Kind::Wave,
                        tr("current_media_waveform_cache"),
                        media,
                    ),
                ] {
                    let v = target.clone();
                    m = m.item(PopupMenuItem::new(title).disabled(!enabled).on_click(
                        move |_, w, cx| {
                            let _ = v.update(cx, |this, cx| this.clean_files(kind, title, w, cx));
                        },
                    ));
                }
                m
            },
        );
        let language = self.prefs.language;
        let v = view.clone();
        m = m.submenu(tr("language"), window, ctx, move |mut sub, _, _| {
            for &(i, label) in i18n::LANGUAGES {
                let v = v.clone();
                sub = sub.item(PopupMenuItem::new(label).checked(i == language).on_click(
                    move |_, _, cx| {
                        let _ = v.update(cx, |this, cx| {
                            this.prefs.language = i;
                            i18n::select(this.prefs.language);
                            this.persist_settings(cx);
                        });
                    },
                ));
            }
            sub
        });
        m = m.separator();
        let tools = view.clone();
        m = m.item(
            PopupMenuItem::new(tr("toolbar")).on_click(move |_, w, cx| {
                let _ = tools.update(cx, |this, cx| this.toolbar_settings(w, cx));
            }),
        );
        let layout_view = view.clone();
        m = m.item(
            PopupMenuItem::new(tr("panel_order")).on_click(move |_, w, cx| {
                let view = layout_view.clone();
                w.open_dialog(cx, move |d, w, cx| {
                    let d = d.centered();
                    let widest = LABELS.iter()
                        .map(|name| commands::label_width(w, tr(name), 0.75))
                        .fold(0_f32, f32::max);
                    let mut grid = div().flex().flex_col().gap_3();
                    for row in 0..2 {
                        let mut line = div().flex().gap_3();
                        for i in row * 3..row * 3 + 3 {
                            let selected = i == order;
                            let view = view.clone();
                            let colors = controls::palette(selected, cx);
                            line = line.child(
                                div()
                                    .id(("panel-order", i))
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap_2()
                                    .p_2()
                                    .rounded_lg()
                                    .map(|tile| colors.tile(tile))
                                    .cursor_pointer()
                                    .child(panel_preview(ORDERS[i]))
                                    .child(div().text_xs().child(tr(LABELS[i])))
                                    .on_click(move |_, w, cx| {
                                        let _ = view.update(cx, |this, cx| {
                                            this.prefs.order = i;
                                            this.persist_settings(cx);
                                        });
                                        w.close_dialog(cx);
                                    }),
                            );
                        }
                        grid = grid.child(line);
                    }
                    d.w(commands::dialog_width(w, 704., 3. * widest + 120.))
                        .title(commands::centered(tr("panel_order")))
                        .close_button(true)
                        .child(grid)
                });
            }),
        );
        m.item(
            PopupMenuItem::new(tr("theme"))
                .on_click(move |_, w, cx| themes::picker(view.clone(), w, cx)),
        )
    }
    pub fn persist_settings(&mut self, cx: &mut Context<Self>) {
        self.queue_settings(cx, |_| {});
    }

    pub(super) fn queue_settings(
        &mut self,
        cx: &mut Context<Self>,
        rollback: impl FnOnce(&mut Self) + 'static,
    ) {
        cx.notify();
        if cfg!(test) {
            return;
        }
        let snapshot = self.prefs.snapshot_settings();
        let pending = cx.default_global::<SettingsWrites>();
        pending.revision += 1;
        let revision = pending.revision;
        let previous = pending.tail.take();
        // Wait asynchronously for the previous write. Never hold a disk lock on the UI thread.
        let task = cx.spawn(async move |weak, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            if cx.update(|cx| cx.default_global::<SettingsWrites>().revision != revision) {
                return;
            }
            let result = cx
                .background_executor()
                .spawn(async move {
                    let path = settings();
                    fs::create_dir_all(path.parent().unwrap())?;
                    write(&path, snapshot.to_string().as_bytes())
                })
                .await;
            if let Err(error) = result {
                let _ = weak.update(cx, |this, cx| {
                    if cx.default_global::<SettingsWrites>().revision == revision {
                        rollback(this);
                        this.message = format!("{} • {error}", tr("settings"));
                        cx.notify();
                    }
                });
            }
        });
        cx.default_global::<SettingsWrites>().tail = Some(task);
    }
}

// Keep the final write alive even after the last editor window has gone away.
#[derive(Default)]
struct SettingsWrites {
    revision: u64,
    tail: Option<Task<()>>,
}
impl Global for SettingsWrites {}

// Include geometry in the shutdown barrier without superseding settings snapshots.
pub(super) fn save_geometry(path: PathBuf, data: String, cx: &mut App) {
    let previous = pending_settings(cx);
    let task = cx.spawn(async move |cx| {
        if let Some(task) = previous {
            task.await;
        }
        let result = cx
            .background_executor()
            .spawn(async move {
                fs::create_dir_all(path.parent().unwrap())?;
                write(&path, data.as_bytes())
            })
            .await;
        if let Err(e) = result {
            eprintln!("Dialog geometry: {e}");
        }
    });
    cx.default_global::<SettingsWrites>().tail = Some(task);
}

pub(super) fn pending_settings(cx: &mut App) -> Option<Task<()>> {
    cx.default_global::<SettingsWrites>().tail.take()
}

// The preview uses the same panel indices and stacking order as the editor.
fn panel_preview(order: [usize; 3]) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let width = f32::from(bounds.size.width);
            let mut y = 0.;
            for panel in order {
                let mut rect = |x: f32, top: f32, dx: f32, dy: f32, color: u32| {
                    w.paint_quad(fill(
                        Bounds::new(
                            bounds.origin + point(px(x), px(y + top)),
                            size(px(dx), px(dy)),
                        ),
                        rgb(color),
                    ));
                };
                match panel {
                    0 => {
                        let split = (width * 0.65).round();
                        rect(0., 0., split, 44., 0x0b191d);
                        rect(0., 21., split, 1., 0x28695c);
                        rect(22., 3., 36., 38., 0x183651);
                        for i in 0..((split - 4.) / 2.) as usize {
                            let x = i as f32;
                            let h = 2.
                                + (x * 0.15).sin().abs()
                                    * ((x * 1.83).cos().abs() * 17. + (x * 0.37).sin().abs() * 15.);
                            rect(2. + 2. * x, 22. - h / 2., 1.4, h, 0x45e9a6);
                        }
                        for i in 0..9 {
                            rect(43., i as f32 * 5., 1., 3., 0xffdf55);
                        }
                        rect(split + 3., 0., width - split - 3., 44., 0x213d63);
                        let center = (split + width) / 2.;
                        for i in 0..11 {
                            let x = i as f32;
                            rect(center - 3. + x, 11. + x * 0.65, 1., 15. - x * 1.3, 0xe3f1ff);
                        }
                        rect(center - 15., 34., 32., 2., 0xffffff);
                        y += 48.;
                    }
                    1 => {
                        rect(0., 0., width, 50., 0x111823);
                        rect(0., 0., width, 6., 0x354254);
                        rect(0., 17., width, 11., 0x224881);
                        for (i, len) in [0.48, 0.31, 0.39, 0.24].into_iter().enumerate() {
                            let top = 10. + i as f32 * 11.;
                            rect(6., top, 5., 3., 0x8190a6);
                            rect(17., top, 20., 3., 0x50ddb2);
                            rect(43., top, 20., 3., 0x50ddb2);
                            rect(70., top, width * len, 3., 0xd0d9e7);
                            rect(
                                width - 14.,
                                top - 2.,
                                10.,
                                7.,
                                [0x68dba2, 0xf5c764, 0xf48d89, 0x68dba2][i],
                            );
                        }
                        y += 54.;
                    }
                    _ => {
                        rect(0., 0., width, 32., 0x252237);
                        rect(0., 0., 3., 32., 0xb697ff);
                        rect(10., 9., 17., 3., 0xf19ad6);
                        rect(31., 9., width * 0.58, 3., 0xf3eeff);
                        rect(10., 19., width * 0.44, 3., 0xd0c7ec);
                        rect(13. + width * 0.44, 16., 1., 9., 0xffffff);
                        y += 36.;
                    }
                }
            }
        },
    )
    .w_full()
    .h(px(134.))
}

#[cfg(test)]
mod subtitle_rule_tests {
    use super::SubtitleRules;

    #[test]
    fn netflix_preserves_custom_limits() {
        let mut rules: SubtitleRules = serde_json::from_str(r#"{"min_gap":70}"#).unwrap();
        assert_eq!(rules.gap_ms(None), 70);
        rules.netflix = true;
        assert_eq!(rules.gap_ms(Some((25, 1))), 80);
        rules.netflix = false;
        assert_eq!(rules.gap_ms(None), 70);
    }

    #[test]
    fn blank_new_subtitle() {
        let mut rules = SubtitleRules::default();
        assert_eq!(rules.text, "");
        for text in ["Nowy napis", "New subtitle", "Custom"] {
            rules.text = text.into();
            rules.migrate_text(true);
            assert_eq!(rules.text, text);
            rules.migrate_text(false);
            assert_eq!(rules.text, if text == "Custom" { text } else { "" });
        }
    }

    #[test]
    fn disabled_and_inclusive_duration_limits() {
        let mut rules = SubtitleRules::default();
        assert!(rules.valid());
        assert!(!rules.duration_warning(60_001));
        rules.min_ms = 800;
        rules.max_ms = 6000;
        assert!(rules.duration_warning(799));
        assert!(!rules.duration_warning(800));
        assert!(!rules.duration_warning(6000));
        assert!(rules.duration_warning(6001));
        rules.max_ms = 500;
        assert!(!rules.valid());
        rules.max_ms = 0;
        assert!(rules.valid());
    }
}

#[cfg(test)]
mod wave_tests {
    use super::{WaveColors, WaveOptions};
    #[test]
    fn legacy_wave_settings_keep_user_options() {
        let mut wave: WaveOptions =
            serde_json::from_str(r#"{"captions":false,"font_px":17}"#).unwrap();
        assert_eq!(wave.colors, WaveColors::default());
        wave.colors.active = 0x451234;
        let copy: WaveOptions =
            serde_json::from_value(serde_json::to_value(wave).unwrap()).unwrap();
        assert!(!copy.captions);
        assert_eq!(copy.font_px, 17);
        assert_eq!(wave.colors, copy.colors);
    }
}
