use super::*;
use std::sync::Arc;
use translation_memory::{Entry, Hit};

#[derive(PartialEq, Eq)]
struct Key {
    active: usize,
    actor: Option<String>,
    times: (u64, u64),
    tc: u64,
    len: usize,
    delivery: Option<bool>,
    sources: [Option<(PathBuf, i64)>; 2],
}

#[derive(Default)]
pub(super) struct Memory {
    pub links: Vec<PathBuf>,
    pub failed: std::collections::BTreeMap<PathBuf, String>,
    pub empty: Vec<PathBuf>,
    shared: Arc<Vec<Entry>>,
    loading: Option<Task<()>>,
    search: Option<Task<()>>,
    key: Option<Key>,
    pub hits: [Vec<Hit>; 2],
    pub pending: bool,
    pub reading: bool,
    pub scanning: bool,
}

impl Memory {
    pub fn invalidate(&mut self) {
        self.pending = false;
        self.key = None;
        self.search = None;
        self.hits = Default::default();
    }
}

impl Editor {
    pub(super) fn pick_series(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog || self.tm.scanning {
            return;
        }
        let picker = AsyncFileDialog::new().set_parent(w);
        let session = self.prefs.session;
        let mut excluded = self.tm.links.clone();
        excluded.extend(self.nav.project.clone());
        self.dialog = true;
        cx.spawn_in(w, async move |weak, cx| {
            let folder = picker.pick_folder().await;
            let ready = weak.update(cx, |this, cx| {
                this.dialog = false;
                cx.notify();
                if session != this.prefs.session || folder.is_none() {
                    return false;
                }
                this.tm.scanning = true;
                true
            });
            let Some(folder) = folder.filter(|_| matches!(ready, Ok(true))) else {
                return;
            };
            let root = folder.path().to_owned();
            let (root, projects, errors) = cx
                .background_executor()
                .spawn(async move {
                    let (projects, errors) = translation_memory::discover(&root, &excluded);
                    (root, projects, errors)
                })
                .await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    if session != this.prefs.session {
                        return;
                    }
                    this.tm.scanning = false;
                    cx.notify();
                    let owner = cx.weak_entity();
                    let scroll = ScrollHandle::new();
                    let selected =
                        std::rc::Rc::new(std::cell::RefCell::new(vec![true; projects.len()]));
                    let projects = Arc::new(projects);
                    w.open_dialog(cx, move |d, w, cx| {
                        use gpui_kit::component::checkbox::Checkbox;
                        let count = selected.borrow().iter().filter(|v| **v).count();
                        let all = selected.clone();
                        let mut panel = div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(root.display().to_string());
                        if projects.is_empty() {
                            panel = panel.child(tr("no_results"));
                        } else {
                            panel = panel.child(
                                Checkbox::new("tm-all")
                                    .checked(count == projects.len())
                                    .label(format!(
                                        "{} · {count}/{}",
                                        tr("select_all"),
                                        projects.len()
                                    ))
                                    .on_change(move |on, w, _| {
                                        all.borrow_mut().fill(*on);
                                        w.refresh();
                                    }),
                            );
                        }
                        let mut list = div()
                            .id("tm-series")
                            .track_scroll(&scroll)
                            .overflow_y_scroll()
                            .max_h(w.viewport_size().height * 0.48);
                        for (i, path) in projects.iter().enumerate() {
                            let set = selected.clone();
                            let label = path
                                .strip_prefix(&root)
                                .unwrap_or(path)
                                .display()
                                .to_string();
                            list = list.child(
                                div().py_1().child(
                                    Checkbox::new(("tm-project", i))
                                        .checked(selected.borrow()[i])
                                        .label(label)
                                        .on_change(move |on, w, _| {
                                            set.borrow_mut()[i] = *on;
                                            w.refresh();
                                        }),
                                ),
                            );
                        }
                        for err in &errors {
                            list =
                                list.child(div().text_color(cx.theme().warning).child(err.clone()));
                        }
                        if !projects.is_empty() || !errors.is_empty() {
                            panel = panel.child(controls::scroll_column(list, &scroll));
                        }
                        let selected = selected.clone();
                        let projects = projects.clone();
                        let owner = owner.clone();
                        d.centered()
                            .w(px(680.).min(w.viewport_size().width * 0.9))
                            .title(tr("tm.folder"))
                            .child(panel)
                            .footer(commands::footer("OK", Some(tr("cancel")), cx))
                            .on_ok(move |_, _, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    if this.prefs.session != session {
                                        return;
                                    }
                                    let before = this.tm.links.len();
                                    for (path, checked) in
                                        projects.iter().zip(selected.borrow().iter())
                                    {
                                        if *checked
                                            && this.nav.project.as_ref() != Some(path)
                                            && !this.tm.links.contains(path)
                                        {
                                            this.tm.links.push(path.clone());
                                        }
                                    }
                                    if this.tm.links.len() != before {
                                        this.message = tr("save_project").into();
                                        this.reload_memory(cx);
                                    }
                                });
                                true
                            })
                    });
                })
            });
        })
        .detach();
    }

    pub(super) fn pick_memory(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let picker = AsyncFileDialog::new()
            .set_parent(w)
            .add_filter("VisualSubSync", &["vssprj"]);
        let session = self.prefs.session;
        self.dialog = true;
        cx.spawn(async move |weak, cx| {
            let files = picker.pick_files().await;
            let _ = weak.update(cx, |this, cx| {
                this.dialog = false;
                cx.notify();
                if session != this.prefs.session {
                    return;
                }
                let Some(files) = files else { return };
                for file in files {
                    let path = file.path().to_owned();
                    if this.nav.project.as_ref() != Some(&path) && !this.tm.links.contains(&path) {
                        this.tm.links.push(path);
                    }
                }
                this.message = tr("save_project").into();
                this.reload_memory(cx);
            });
        })
        .detach();
    }

    pub(super) fn reload_memory(&mut self, cx: &mut Context<Self>) {
        self.tm.loading = None;
        self.tm.reading = !self.tm.links.is_empty();
        self.tm.shared = Default::default();
        self.tm.failed.clear();
        self.tm.empty.clear();
        self.tm.invalidate();
        cx.notify();
        if self.tm.links.is_empty() {
            return;
        }
        let paths = self.tm.links.clone();
        let current = self.nav.project.clone();
        let work = cx.background_executor().spawn(async move {
            let mut entries = vec![];
            let mut failed = std::collections::BTreeMap::new();
            let mut empty = vec![];
            let mut seen = std::collections::BTreeSet::new();
            if let Some(path) = current {
                seen.insert(path.canonicalize().unwrap_or(path));
            }
            for path in paths {
                if !seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())) {
                    continue;
                }
                match translation_memory::load(&path) {
                    Ok(items) if !items.is_empty() => entries.extend(items),
                    Ok(_) => empty.push(path),
                    Err(error) => {
                        failed.insert(path, error);
                    }
                }
            }
            (entries, failed, empty)
        });
        self.tm.loading = Some(cx.spawn(async move |weak, cx| {
            let (entries, failed, empty) = work.await;
            let _ = weak.update(cx, |this, cx| {
                this.tm.reading = false;
                this.tm.shared = Arc::new(entries);
                this.tm.failed = failed;
                this.tm.empty = empty;
                this.tm.invalidate();
                cx.notify();
            });
        }));
    }

    pub(super) fn update_memory(&mut self, cx: &mut Context<Self>) {
        if self.rows.is_empty() || self.references.iter().all(Option::is_none) {
            self.tm.invalidate();
            return;
        }
        let cue = self.current();
        let key = Key {
            active: self.index,
            actor: cue.3.as_ref().map(|r| r.actor.clone()),
            times: (cue.0, cue.1),
            tc: self.tc,
            len: self.rows.len(),
            delivery: self.nav.search.delivery,
            sources: self
                .references
                .each_ref()
                .map(|r| r.as_ref().map(|r| (r.path.clone(), r.delay.ms))),
        };
        if self.tm.key.as_ref() == Some(&key) {
            return;
        }
        self.tm.key = Some(key);
        self.tm.pending = true;
        self.tm.hits = Default::default();
        // Cancel a superseded lookup before copying the document during fast navigation.
        self.tm.search = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(120))
                .await;
            let Ok(work) = weak.update(cx, |this, cx| {
                let shared = this.tm.shared.clone();
                let active = this.index;
                let rows = this.rows.clone();
                let sources = this
                    .references
                    .each_ref()
                    .map(|r| r.as_ref().map(|r| r.rows.clone()).unwrap_or_default());
                let track = wave_track::Track(this.nav.search.delivery);
                let tc = this.tc;
                cx.background_executor().spawn(async move {
                    std::array::from_fn(|i| {
                        translation_memory::lookup(
                            &sources[i],
                            &rows,
                            active,
                            tc,
                            track,
                            &shared,
                            i,
                        )
                    })
                })
            }) else {
                return;
            };
            let hits = work.await;
            let _ = weak.update(cx, |this, cx| {
                this.tm.hits = hits;
                this.tm.pending = false;
                cx.notify();
            });
        }));
    }
}

impl Editor {
    fn best_translation(&self) -> Option<(usize, &Hit)> {
        if self.nav.mode.timing() || self.tm.pending {
            return None;
        }
        translation_memory::automatic(&self.tm.hits, &self.current().2, None)
    }

    pub(super) fn insert_translation(
        &mut self,
        text: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.rows.is_empty()
            || self.nav.mode.timing()
            || self.text.read(cx).value().as_ref() != self.current().2
        {
            return;
        }
        self.checkpoint();
        self.rows[self.index].2 = text.clone();
        self.text.update(cx, |f, cx| {
            f.set_value(text, w, cx);
            f.focus(w, cx);
        });
        self.refresh_report(w, cx);
        cx.notify();
    }

    fn memory_binding_taken(&self) -> bool {
        self.prefs.shortcuts.iter().any(|(slot, binding)| {
            binding == "Alt+Enter" && self.hint(slot.rsplit(':').next().unwrap_or(slot)) == binding
        })
    }

    pub(super) fn memory_key(
        &mut self,
        key: &Keystroke,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if key.key != "enter"
            || key.modifiers
                != (Modifiers {
                    alt: true,
                    ..Default::default()
                })
            || self.dialog
            || self.drag.is_some()
            || !(self.text.read(cx).focus_handle(cx).is_focused(w) || self.list_focus.is_focused(w))
            || self.memory_binding_taken()
        {
            return false;
        }
        let Some((_, hit)) = self.best_translation() else {
            return false;
        };
        self.insert_translation(hit.text.clone(), w, cx);
        true
    }

    pub(super) fn inline_translation(
        &self,
        widths: [f32; 3],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (slot, hit) = self.best_translation()?;
        let context = hit.context(tr("tm.current"), true);
        let tooltip = format!(
            "{}\n{}\n{}",
            hit.context(tr("tm.current"), false),
            hit.differences(),
            hit.text
        );
        let text = hit.text.clone();
        let shortcut = if self.memory_binding_taken() {
            String::new()
        } else {
            keys::display_binding("Alt+Enter")
        };
        let accent = rgb(match (hit.score == 100, self.prefs.light) {
            (true, false) => 0x55d98b,
            (true, true) => 0x12653a,
            (false, false) => 0x6cb2ff,
            (false, true) => 0x005398,
        });
        let background = if self.prefs.light {
            let mut bg = cx.theme().input_background();
            bg.l *= 0.92;
            bg
        } else {
            cx.theme().background
        };
        let comparison = |label: &'static str, text: StyledText| {
            bar()
                .mx_2()
                .child(cell(label, 24.).text_color(cx.theme().muted_foreground))
                .child(div().min_w_0().flex_1().truncate().child(text))
        };
        let panel = |width| {
            div()
                .w(relative(width))
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .justify_center()
                .rounded_md()
                .border_l(px(3.))
                .border_color(accent)
                .bg(background)
        };
        let line = || div().mx_2().min_w_0().truncate();
        let mut strip = div()
            .id("inline-translation")
            .size_full()
            .flex()
            .text_size(px(13.))
            .line_height(px(19.))
            .cursor_pointer()
            .child(
                panel(widths[0])
                    .child(
                        bar()
                            .mx_2()
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(accent)
                                    .child(format!("TM {}%", hit.score)),
                            )
                            .child(div().min_w_0().truncate().child(context))
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(cx.theme().link)
                                    .child(shortcut),
                            ),
                    )
                    .child(line().child(status_line::single_line(&hit.text))),
            );
        for (i, j) in (0..2).filter(|&j| self.references[j].is_some()).enumerate() {
            strip = strip
                .child(div().flex_none().w(px(8.)))
                .child(if j == slot {
                    panel(widths[i + 1])
                        .child(comparison(
                            "↑",
                            comparison_line(&hit.query, &hit.changes[0], self.prefs.light, ""),
                        ))
                        .child(comparison("TM", source_text(hit, self.prefs.light, "")))
                } else {
                    div().w(relative(widths[i + 1])).min_w_0()
                });
        }
        Some(
            strip
                .tooltip(move |w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tooltip.clone()).build(w, cx)
                })
                .on_click(cx.listener(move |this, _, w, cx| {
                    if this
                        .best_translation()
                        .is_some_and(|(i, h)| i == slot && h.text == text)
                    {
                        this.insert_translation(text.clone(), w, cx);
                    }
                }))
                .into_any_element(),
        )
    }
}

pub(super) fn source_text(hit: &Hit, light: bool, prefix: &str) -> StyledText {
    comparison_line(&hit.source, &hit.changes[1], light, prefix)
}

fn comparison_line(
    source: &str,
    changes: &[std::ops::Range<usize>],
    light: bool,
    prefix: &str,
) -> StyledText {
    let highlights = changes.iter().map(|r| {
        let number = source[r.clone()].chars().any(char::is_numeric);
        let color = match (number, light) {
            (true, false) => 0xffbe55,
            (true, true) => 0x944600,
            (false, false) => 0x82c4ff,
            (false, true) => 0x005398,
        };
        (
            r.start + prefix.len()..r.end + prefix.len(),
            HighlightStyle {
                color: Some(rgb(color).into()),
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            },
        )
    });
    StyledText::new(format!("{prefix}{source}")).with_highlights(highlights.collect::<Vec<_>>())
}
