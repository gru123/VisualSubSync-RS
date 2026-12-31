//! A delivery is a projection of the master. Saving and undo always use the master.
use super::*;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};

pub(super) fn view_title(mode: Option<bool>) -> &'static str {
    match mode {
        None => "all",
        Some(false) => "fn.full",
        Some(true) => "fn.track",
    }
}

pub(super) fn view_menu(view: &WeakEntity<Editor>, mut menu: PopupMenu, cx: &App) -> PopupMenu {
    let Some(editor) = view.upgrade() else {
        return menu;
    };
    let editor = editor.read(cx);
    let counts = wave_track::Track::view_counts(&editor.rows);
    for (mode, count) in [None, Some(false), Some(true)].into_iter().zip(counts) {
        let owner = view.clone();
        menu = menu.item(
            PopupMenuItem::new(format!("{} · {count}", tr(view_title(mode))))
                .checked(editor.nav.search.delivery == mode)
                .on_click(move |_, w, cx| {
                    let _ = owner.update(cx, |v, cx| v.show_delivery(mode, w, cx));
                }),
        );
    }
    menu
}

impl Editor {
    pub(super) fn set_delivery(
        &mut self,
        i: usize,
        value: Delivery,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if i >= self.rows.len() || self.rows[i].delivery() == value || self.draft(cx).is_err() {
            return;
        }
        self.checkpoint();
        self.rows[i].ensure_actor().delivery = value;
        self.message = tr("fn.save").into();
        self.refresh_filter();
        self.focus_delivery(w, cx);
        self.refresh_report(w, cx);
        cx.notify();
    }

    pub(super) fn focus_after_delete(&mut self, index: usize) {
        let track = wave_track::Track(self.nav.search.delivery);
        self.index = track
            .after_delete(&self.rows, index.min(self.rows.len()))
            .unwrap_or_else(|| {
                if track.0.is_some() {
                    self.nav.search.delivery = None;
                    self.nav.search.filtered = None;
                }
                index.min(self.rows.len().saturating_sub(1))
            });
        self.refresh_filter();
    }

    fn focus_delivery(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.nav.search.delivery.is_some()
            && let Some(ids) = &self.nav.search.filtered
            && let Err(pos) = ids.binary_search(&self.index)
            && let Some(&next) = ids.get(pos).or_else(|| ids.last())
        {
            self.run(Select(next), w, cx);
        }
    }

    pub(super) fn show_delivery(
        &mut self,
        forced: Option<bool>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.draft(cx).is_err() {
            return;
        }
        self.selection = Default::default();
        if self.nav.search.delivery != forced {
            self.stop();
            self.video.invalidate();
        }
        self.nav.search.delivery = forced;
        self.nav.search.filtered = None;
        self.refresh_filter();
        self.focus_delivery(w, cx);
        self.scroll_row(self.index);
        self.refresh_report(w, cx);
        cx.notify();
    }

    pub(super) fn export_delivery(&mut self, forced: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.rows.is_empty() || self.save_pending {
            return;
        }
        let mut rows = self.rows.clone();
        match self.draft(cx) {
            Ok(c) => rows[self.index] = c,
            Err(e) => {
                self.message = e;
                cx.notify();
                return;
            }
        }
        rows.retain(|r| r.delivery().includes(forced));
        if rows.is_empty() {
            self.message = tr("docx.empty").into();
            cx.notify();
            return;
        }
        if let Err(e) = project::shift(&mut rows, self.tc, 0) {
            self.message = e;
            cx.notify();
            return;
        }
        for r in &mut rows {
            if r.is_ass() {
                let mut plain = String::new();
                list_edit::tokens(&r.2, |s, tag| {
                    if !tag {
                        plain.push_str(s)
                    }
                });
                r.2 = plain;
            }
        }
        let mut protected = self
            .references
            .iter()
            .flatten()
            .map(|r| r.path.clone())
            .collect::<Vec<_>>();
        protected.extend(self.prefs.source.clone());
        protected.extend(self.nav.project.clone());
        protected.extend(self.media.clone());
        let mut name = self
            .prefs
            .source
            .clone()
            .unwrap_or_else(|| PathBuf::from("subtitles"));
        name.set_extension(if forced { "fn.srt" } else { "full.srt" });
        let backup = self.prefs.backup;
        self.pick_output(
            name,
            vec![
                ("SubRip", vec!["srt"]),
                ("TTML", vec!["ttml"]),
                ("IMSC", vec!["imsc"]),
            ],
            w,
            cx,
            move |this, mut path, w, cx| {
                let inferred = path.extension().is_none();
                if inferred {
                    path.set_extension("srt");
                }
                let Some(ext @ ("srt" | "ttml" | "imsc")) = web::extension(&path) else {
                    this.message = "Save as .srt, .ttml or .imsc".into();
                    cx.notify();
                    return;
                };
                let rows = rows.clone();
                let protected = protected.clone();
                let task = cx.background_executor().spawn(async move {
                    let data = with_bom(&web::encode(ext, &rows)?);
                    subtitle_save::save(&path, &data, backup, inferred, &protected)
                });
                this.message = tr("drive.wait").into();
                cx.notify();
                cx.spawn_in(w, async move |weak, cx| {
                    let result = task.await;
                    let _ = cx.update(|_, cx| {
                        weak.update(cx, |v, cx| {
                            v.message =
                                result.err().unwrap_or_else(|| tr("subtitles_saved").into());
                            cx.notify()
                        })
                    });
                })
                .detach();
            },
        );
    }
}
