mod ass;
mod config;
mod docx_gen;
use super::*;
use ass::Zdarzenie;
use config::Config;
use gpui_kit::component::tab::{Tab, TabBar};
use serde_json::Value;

const CONFIG: &str = "dialogue_export.json";
const GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "document",
        &[
            ("title", "title"),
            ("translator", "translator_and_contact"),
            ("footer_version", "version"),
            ("footer_text", "text"),
            ("footer_narrator", "narrated_by"),
        ],
    ),
    (
        "pauses",
        &[
            ("new_paragraph_s", "new_paragraph_from_s"),
            ("medium_pause_s", "medium_pause_from_s"),
            ("long_pause_s", "long_pause_from_s"),
            ("new_timecode_s", "new_timecode_from_s"),
            ("medium_marker", "medium_pause_marker"),
            ("long_marker", "long_pause_marker"),
            ("interval_s", "extra_timecode_every_s_0_disables"),
        ],
    ),
    (
        "appearance",
        &[
            ("font", "font_name"),
            ("font_size_pt", "size_pt"),
            ("paragraph_spacing_pt", "space_after_line_pt"),
            ("indent_cm", "indent_cm"),
        ],
    ),
    (
        "title_cards",
        &[
            ("card_actors", "card_actors_separate_with_semicolons"),
            ("highlight_markers", "highlights_separate_with_semicolons"),
        ],
    ),
];
pub struct Form {
    fields: Vec<(&'static str, &'static str, Entity<InputState>)>,
    tab: usize,
    colors: [u32; 2],
    pages: bool,
    legacy: bool,
}
fn settings() -> PathBuf {
    speakers::home().join(CONFIG)
}
fn load() -> Result<Config, String> {
    let mut path = settings();
    if !path.exists() {
        path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name(CONFIG);
    }
    if !path.exists() {
        return Ok(Config::default());
    }
    Config::from_settings(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
impl Form {
    fn new(cfg: Config, w: &mut Window, cx: &mut Context<Editor>) -> Self {
        let v = serde_json::to_value(&cfg).unwrap();
        let fields = GROUPS
            .iter()
            .flat_map(|(_, items)| items.iter())
            .map(|&(key, label)| {
                let text = match &v[key] {
                    Value::String(s) => s.clone(),
                    Value::Array(a) => a
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("; "),
                    n => n.to_string(),
                };
                (
                    key,
                    label,
                    cx.new(|cx| InputState::new(w, cx).default_value(text)),
                )
            })
            .collect();
        Self {
            fields,
            tab: 0,
            colors: [
                read_color(&cfg.card_color, 0xffff00),
                read_color(&cfg.highlight_color, 0xff0000),
            ],
            pages: cfg.page_numbers,
            legacy: false,
        }
    }
    fn config(&self, cx: &App) -> Result<Config, String> {
        let mut v = serde_json::to_value(Config::default()).unwrap();
        for (key, label, input) in &self.fields {
            let text = input.read(cx).value().to_string();
            v[*key] = match &v[*key] {
                Value::Number(_) => {
                    let n = text
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|n| (0.0..=86400.).contains(n))
                        .ok_or_else(|| format!("{} • {}", tr("docx.number"), tr(*label)))?;
                    Value::from(n)
                }
                Value::Array(_) => Value::Array(
                    text.split(';')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(Value::from)
                        .collect(),
                ),
                _ => Value::from(text),
            }
        }
        let mut cfg: Config = serde_json::from_value(v).map_err(|e| e.to_string())?;
        cfg.page_numbers = self.pages;
        cfg.card_color = format!("{:06X}", self.colors[0]);
        cfg.highlight_color = format!("{:06X}", self.colors[1]);
        if cfg.new_paragraph_s > cfg.medium_pause_s
            || cfg.medium_pause_s > cfg.long_pause_s
            || cfg.long_pause_s > cfg.new_timecode_s
        {
            return Err("Set pause thresholds in ascending order.".into());
        }
        if cfg.font.trim().is_empty()
            || !(1.0..=200.).contains(&cfg.font_size_pt)
            || cfg.indent_cm > 18.
        {
            return Err("Check the font, size and indentation.".into());
        }
        Ok(cfg)
    }
}
fn events(rows: &[Cue], legacy: bool) -> Vec<Zdarzenie> {
    rows.iter()
        .filter_map(|Cue(a, b, text, event)| {
            let e = event.as_ref()?;
            let empty = text.trim().is_empty();
            if empty && !legacy && !e.scene {
                return None;
            }
            let start = ((a + 5) / 10) as i64;
            Some(Zdarzenie {
                start,
                end: (((b + 5) / 10) as i64).max(start + 1),
                name: e.actor.trim().into(),
                text: text.replace('\n', "\\N"),
                scene: e.scene || empty,
            })
        })
        .collect()
}
fn read_color(raw: &str, fallback: u32) -> u32 {
    let hex = raw.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return fallback;
    }
    u32::from_str_radix(hex, 16).unwrap_or(fallback)
}
// Light and mid-tone fills keep black dialogue text legible in Word.
const COLORS: [(&str, u32); 20] = [
    ("docx.color.yellow", 0xffff00),
    ("docx.color.gold", 0xffcc00),
    ("docx.color.orange", 0xff9933),
    ("docx.color.coral", 0xff7066),
    ("docx.color.red", 0xff0000),
    ("docx.color.pink", 0xff83c2),
    ("docx.color.violet", 0xbb91ff),
    ("docx.color.sky", 0x6abaff),
    ("docx.color.turquoise", 0x42dbcb),
    ("docx.color.green", 0x68dc77),
    ("docx.color.cream", 0xfff6bb),
    ("docx.color.sand", 0xffe4a6),
    ("docx.color.peach", 0xffd2b2),
    ("docx.color.salmon", 0xffb5aa),
    ("docx.color.blush", 0xffd9eb),
    ("docx.color.lavender", 0xe2d6ff),
    ("docx.color.light_blue", 0xc6e5ff),
    ("docx.color.mint", 0xbaffd8),
    ("docx.color.light_gray", 0xd7dce2),
    ("docx.color.white", 0xffffff),
];
#[cfg(all(test, feature = "ui-tests"))]
impl Form {
    pub(super) fn verify_choices(&self, cx: &App) {
        let cfg = self.config(cx).unwrap();
        assert_eq!(cfg.card_color, "FF9933");
        assert_eq!(cfg.highlight_color, "42DBCB");
        assert!(!cfg.page_numbers && self.legacy);
    }
}
impl Editor {
    fn palette(&self, slot: usize, cx: &mut Context<Self>) -> Div {
        let accent = controls::palette(true, cx).fg;
        let selected = self.dialogue.as_ref().unwrap().colors[slot];
        let (id, title, sample) = if slot == 0 {
            ("card-color", "docx.color.card_bg", "CARD   Warsaw")
        } else {
            ("highlight-color", "docx.color.highlight_bg", "CARD   (omitted)")
        };
        let name = COLORS
            .iter()
            .find(|(_, c)| *c == selected)
            .map_or("docx.color.custom", |(n, _)| *n);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .py_2()
            .child(
                bar()
                    .child(div().w(px(150.)).child(tr(title)))
                    .child(
                        div()
                            .w(px(220.))
                            .px_2()
                            .py_1()
                            .bg(rgb(selected))
                            .text_color(rgb(0))
                            .child(sample),
                    )
                    .child(tr(name)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(COLORS.iter().enumerate().map(|(i, &(label, color))| {
                        let active = selected == color;
                        div()
                            .id((id, i))
                            .test_support()
                            .size(px(30.))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .bg(rgb(color))
                            .text_color(rgb(0))
                            .border_2()
                            .border_color(if active { accent } else { cx.theme().border })
                            .hover(move |d| d.border_color(accent))
                            .tooltip(move |w, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(tr(label)).build(w, cx)
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dialogue.as_mut().unwrap().colors[slot] = color;
                                cx.notify()
                            }))
                    })),
            )
    }

    pub(super) fn open_dialogue(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.ass.is_none() {
            return;
        }
        self.stop();
        self.message.clear();
        match load() {
            Ok(cfg) => {
                self.dialogue = Some(Form::new(cfg, w, cx));
                w.focus(&self.cinema_focus, cx)
            }
            Err(e) => self.message = format!("{} {CONFIG} • {e}", tr("settings_error")),
        }
        cx.notify()
    }
    pub(super) fn dialogue_panel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let form = self.dialogue.as_ref().unwrap();
        let tab = form.tab;
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_4()
            .gap_2()
            .text_color(cx.theme().foreground)
            .track_focus(&self.cinema_focus)
            .child(
                bar().child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "{} • {}: {}",
                            self.name,
                            tr("docx.scenes"),
                            self.rows
                                .iter()
                                .filter(|r| r.3.as_ref().is_some_and(|e| e.scene))
                                .count()
                        )),
                ),
            )
            .child(tr(
                "click_a_start_time_to_mark_a_new",
            ))
            .child(
                TabBar::new("docx-tabs")
                    .folder()
                    .selected_index(tab)
                    .children(GROUPS.iter().enumerate().map(|(i, (title, _))| {
                        Tab::new()
                            .aria_label(tr(title))
                            .child(div().id(("docx-tab", i)).test_support().child(tr(title)))
                    }))
                    .on_click(cx.listener(|this, i: &usize, _, cx| {
                        if let Some(form) = this.dialogue.as_mut() {
                            form.tab = *i;
                            cx.notify();
                        }
                    })),
            )
            .child(
                div()
                    .id(("docx-settings", tab))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(
                        form.fields
                            .iter()
                            .filter(|(k, _, _)| GROUPS[tab].1.iter().any(|(key, _)| key == k))
                            .map(|(_, label, input)| {
                                bar()
                                    .py_1()
                                    .child(div().w(px(270.)).child(tr(*label)))
                                    .child(
                                        div().flex_1().child(Input::new(input).aria_label(tr(*label))),
                                    )
                            }),
                    )
                    .when(tab == 3, |d| {
                        d.child(self.palette(0, cx)).child(self.palette(1, cx))
                    })
                    .when(tab == 0, |d| {
                        d.child(
                            bar()
                                .child(
                                    ui_button("pages", cx)
                                        .tooltip(tr("docx.pages"))
                                        .label(tr("page_numbers"))
                                        .indicate(form.pages, cx)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let f = this.dialogue.as_mut().unwrap();
                                            f.pages = !f.pages;
                                            cx.notify()
                                        })),
                                )
                                .child(
                                    ui_button("legacy", cx)
                                        .tooltip(tr("docx.legacy"))
                                        .label(tr("legacy_ass_empty_subtitles_mark_scenes"))
                                        .indicate(form.legacy, cx)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let f = this.dialogue.as_mut().unwrap();
                                            f.legacy = !f.legacy;
                                            cx.notify()
                                        })),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .text_color(cx.theme().warning)
                    .child(self.message.clone()),
            )
            .child(
                bar()
                    .justify_end()
                    .child(
                        ui_button("docx-close", cx)
                            .tooltip(tr("docx.back"))
                            .label(tr("back"))
                            .disabled(self.dialog)
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.dialogue = None;
                                this.message.clear();
                                w.focus(&this.list_focus, cx);
                                cx.notify()
                            })),
                    )
                    .child(
                        ui_button("docx-save", cx)
                            .tooltip(tr("docx.export"))
                            .label(tr("export_docx"))
                            .indicate(true, cx)
                            .disabled(self.dialog)
                            .on_click(cx.listener(|this, _, w, cx| {
                                match this
                                    .dialogue
                                    .as_ref()
                                    .unwrap()
                                    .config(cx)
                                    .and_then(|_| this.draft(cx))
                                {
                                    Ok(_) => this.run(ExportDocx, w, cx),
                                    Err(e) => {
                                        this.message = e;
                                        cx.notify()
                                    }
                                }
                            })),
                    ),
            )
    }
    pub(super) fn export_dialogue(
        &mut self,
        mut path: PathBuf,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if path.extension().is_none() {
            path.set_extension("docx");
            if path.exists() {
                return Err("File already exists. Select the full name including its extension.".into());
            }
        }
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("docx"))
        {
            return Err("The .docx extension is required.".into());
        }
        let form = self.dialogue.as_ref().ok_or("Missing DOCX settings")?;
        let cfg = form.config(cx)?;
        let mut rows = self.rows.clone();
        project::shift(&mut rows, self.tc, 0)?;
        let cues = events(&rows, form.legacy);
        let footer_cs = self
            .timeline
            .narrator_footer
            .map(|ms| ((ms + self.tc + 5) / 10) as i64);
        if !cues.iter().any(|e| !e.text.trim().is_empty()) {
            return Err(tr("docx.empty").into());
        }
        self.dialog = true;
        self.message = tr("docx.creating").into();
        let saved = tr("saved");
        let warning = tr("docx.settings");
        let settings_bytes = cfg.settings_bytes().map_err(|e| e.to_string())?;
        let task = cx.background_executor().spawn(async move {
            let write = || -> Result<String, Box<dyn std::error::Error>> {
                let tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?.into_temp_path();
                docx_gen::generuj_docx(&cues, &cfg, &tmp, footer_cs)?;
                tmp.persist(&path)?;
                let mut msg = format!("{saved} {}", path.display());
                if let Err(e) = fs::create_dir_all(speakers::home()).and_then(|_| {
                    preferences::write(&settings(), &settings_bytes)
                }) {
                    msg.push_str(&format!(" • {warning} • {e}"))
                }
                Ok(msg)
            };
            write().map_err(|e| e.to_string())
        });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |this, cx| {
                this.dialog = false;
                match result {
                    Ok(msg) => {
                        this.dialogue = None;
                        this.message = msg
                    }
                    Err(e) => this.message = format!("{} • {e}", tr("docx_export_error")),
                }
                cx.notify()
            });
        })
        .detach();
        Ok(())
    }
}

#[::core::prelude::v1::test]
fn reader_document() {
    use std::io::Read;
    let (_,rows)=Ass::parse(concat!("[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
    "Dialogue: 0,0:00:01.00,0:00:01.50,Default,,0,0,0,,\n",
    "Dialogue: 0,0:00:02.00,0:00:03.00,Default,ANNA,0,0,0,,Cześć\n",
    "Dialogue: 0,0:00:03.05,0:00:04.25,Default,ANNA,0,0,0,VSS:scene,{\\i1}Żółw{\\i0}\\N[żuw]\n",
    "Dialogue: 0,0:00:07.00,0:00:08.00,Default,CARD,0,0,0,,WARSAW (FN)")).unwrap();
    let data = events(&rows, false);
    assert_eq!(data.len(), 3);
    assert!(events(&rows, true)[0].scene);
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("dialogue.docx");
    docx_gen::generuj_docx(&data, &Config::default(), &out, None).unwrap();
    let mut archive = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert_eq!(xml.matches("<w:bottom ").count(), 3);
    assert_eq!(xml.matches("ANNA").count(), 2);
    assert!(
        xml.contains("<w:tab/>") || xml.contains("<w:tab />") || xml.contains("<w:tab>"),
        "{:?}",
        xml.match_indices("<w:tab")
            .map(|(i, _)| &xml[i..i + 16])
            .collect::<Vec<_>>()
    );
    for text in [
        "Cześć", "Żółw", "[żuw]", "[00:03]", "WARSAW", "FF0000", "[00:08]",
    ] {
        assert!(xml.contains(text), "{text}")
    }
    assert!(!xml.contains("VSS:scene"));
    drop(archive);
    docx_gen::generuj_docx(&data, &Config::default(), &out, Some(12500)).unwrap();
    let mut archive = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
    xml.clear();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains("[02:05]") && !xml.contains("[00:08]"));
}
