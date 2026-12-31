use super::*;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use list_edit::Edit::{
    self, Clear, Delay, Delete, Dialog, Fix, JoinLines, Karaoke, Lower, Merge, MergeSentences,
    Position, Split, SplitAll, Strip, Style, Title, Upper,
};

const STYLES: &[(&str, Edit)] = &[
    ("bold", Style('b')),
    ("underline", Style('u')),
    ("text_color", Style('c')),
    ("text_size", Style('s')),
    ("top_left", Position(7)),
    ("top_center", Position(8)),
    ("top_right", Position(9)),
    ("bottom_left", Position(1)),
    ("bottom_center", Position(2)),
    ("bottom_right", Position(3)),
    ("middle_left", Position(4)),
    ("middle_center", Position(5)),
    ("middle_right", Position(6)),
    ("lowercase", Lower),
    ("uppercase", Upper),
    ("capitalize_every_word", Title),
];

fn item(view: &WeakEntity<Editor>, label: &'static str, edit: Edit) -> PopupMenuItem {
    let v = view.clone();
    PopupMenuItem::new(tr(label)).on_click(move |_, w, cx| {
        let _ = v.update(cx, |this, cx| this.list_edit(edit, w, cx));
    })
}

pub fn menu(
    view: &WeakEntity<Editor>,
    i: usize,
    mut m: PopupMenu,
    w: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Ok((count, mode)) = view.update(cx, |this, cx| {
        if this.dialog || i >= this.rows.len() {
            return (0, this.nav.mode);
        }
        if !this.selection.contains(this.index, i) {
            this.run(Select(i), w, cx);
            if this.index != i {
                return (0, this.nav.mode);
            }
        }
        (this.selection.rows.len().max(1), this.nav.mode)
    }) else {
        return m;
    };
    if count == 0 {
        return m;
    }
    for (label, before) in [("insert_before", true), ("insert_after", false)] {
        let v = view.clone();
        m = m.item(
            PopupMenuItem::new(tr(label))
                .disabled(mode.locked())
                .on_click(move |_, w, cx| {
                    let _ = v.update(cx, |this, cx| this.run(Insert(i, before), w, cx));
                }),
        );
    }
    let v = view.clone();
    let hot = |label: &'static str, id: &str, op: Edit| {
        let mut item = item(view, label, op);
        if let Some(entity) = view.upgrade() {
            let key = entity.read(cx).hint(id);
            let name = tr(label);
            item = PopupMenuItem::new(format!("{name}    {key}")).on_click({
                let v = view.clone();
                move |_, w, cx| {
                    let _ = v.update(cx, |this, cx| this.list_edit(op, w, cx));
                }
            });
        }
        item
    };
    m.separator()
        .item(hot("delete_del", "remove", Delete).disabled(mode.locked()))
        .item(hot("merge_alt_m", "merge", Merge).disabled(mode.locked() || count < 2))
        .item(item(view, "merge_into_a_dialogue", Dialog).disabled(mode.locked() || count < 2))
        .item(item(view, "split_dialogue", Split).disabled(mode.locked()))
        .item(item(view, "remove_line_breaks", JoinLines))
        .item(hot("delay_ctrl_d", "delay", Delay).disabled(mode.locked()))
        .item(item(view, "fix_errors", Fix))
        .separator()
        .item(hot("text_in_italic_ctrl_i", "italic", Style('i')))
        .submenu(tr("other_styles"), w, cx, move |mut sub, _, _| {
            for &(label, op) in STYLES {
                if matches!(op, Position(7) | Lower) {
                    sub = sub.separator()
                }
                sub = sub.item(item(&v, label, op));
            }
            sub
        })
        .item(item(view, "strip_tags", Strip))
        .separator()
        .item(item(view, "create_karaoke", Karaoke))
        .item(item(view, "clear_karaoke", Clear))
}

impl Editor {
    pub fn list_edit(&mut self, edit: Edit, w: &mut Window, cx: &mut Context<Self>) {
        if self.rows.is_empty() || self.dialog || !self.nav.mode.allows(edit) {
            return;
        }
        w.focus(&self.list_focus, cx);
        if edit == Delay {
            self.input_command("selection_delay", w, cx);
            return;
        }
        let track = wave_track::Track(self.nav.search.delivery);
        let mut ids = if edit == Edit::JoinAll {
            (0..self.rows.len()).collect()
        } else {
            self.selection.targets(self.index)
        };
        ids.retain(|&i| self.rows.get(i).is_some_and(|r| track.shows(r)));
        let Some(&first_id) = ids.first() else { return };
        if matches!(edit, Merge | Dialog)
            && ids
                .iter()
                .any(|&i| self.rows[i].delivery() != self.rows[first_id].delivery())
        {
            self.message = tr("fn.merge_mixed").into();
            cx.notify();
            return;
        }
        let draft = match self.draft(cx) {
            Ok(draft) => draft,
            Err(e) => {
                self.message = e;
                cx.notify();
                return;
            }
        };
        let mut rows = self.rows.clone();
        rows[self.index] = draft.clone();
        let result = if edit == MergeSentences {
            Some(split::merge_sentences(
                &mut rows,
                self.index,
                &self.prefs.markers,
                track,
            ))
        } else if matches!(edit, Split | SplitAll) {
            let mut output = Vec::with_capacity(rows.len());
            let mut active = self.index;
            let fps = self.streams.fps.map(|r| r.ratio());
            for (i, row) in rows.into_iter().enumerate() {
                if i == self.index {
                    active = output.len()
                }
                if track.shows(&row)
                    && (edit == SplitAll || ids.contains(&i))
                    && let Some(parts) = split::dialog(&row, &self.prefs.markers, fps)
                {
                    output.extend(parts);
                } else {
                    output.push(row)
                }
            }
            rows = output;
            Some(active)
        } else {
            list_edit::apply_track(&mut rows, &ids, edit, self.ass.is_some(), track)
        };
        if let Some(first) = result {
            if edit == Fix && self.prefs.rules.netflix && !self.nav.mode.locked() {
                let nf = crate::nf::Timing::new(self.streams.fps.map(|r| r.ratio()));
                let (cuts, visible) = self.scenes.plugin_data();
                for &i in &ids {
                    let old = if i == self.index {
                        &draft
                    } else {
                        &self.rows[i]
                    };
                    rows[i].1 = track
                        .next(&rows, i)
                        .map(|j| &rows[j])
                        .filter(|_| visible)
                        .and_then(|next| {
                            nf.close_gap(old.0, old.1, next.0, cuts, crate::nf::guides::MAX_MS)
                        })
                        .unwrap_or(old.1);
                }
            } else if self.nav.mode.locked() && edit == Fix {
                for (r, old) in rows.iter_mut().zip(&self.rows) {
                    r.1 = old.1;
                }
            }
            if rows != self.rows {
                self.stop();
                self.rows[self.index] = draft;
                self.checkpoint();
                self.rows = rows;
                self.video.invalidate();
                self.message.clear();
                if matches!(
                    edit,
                    Merge | MergeSentences | Dialog | Delete | Split | SplitAll
                ) {
                    if edit == Delete {
                        self.focus_after_delete(first);
                    } else {
                        self.index = first;
                    }
                    self.selection = Default::default();
                    self.timeline.selection = None;
                    self.timeline.cursor = None;
                    self.timeline.offset = None;
                    if !self.rows.is_empty() {
                        self.refresh_filter();
                        self.scroll_row(self.index);
                    }
                }
                self.load(w, cx);
                if edit == Fix {
                    self.refresh_report(w, cx);
                }
            }
        }
        cx.notify()
    }
    pub fn list_binding(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let op = match id {
            "merge" => Merge,
            "dialog" => Dialog,
            "strip" => Strip,
            "fix" => Fix,
            "italic" => Style('i'),
            "bold" => Style('b'),
            "underline" => Style('u'),
            "join" => JoinLines,
            "karaoke" => Karaoke,
            "clear_k" => Clear,
            _ => {
                let Some((_, op)) = id
                    .strip_prefix("style")
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|i| STYLES.get(i + 2))
                else {
                    return false;
                };
                *op
            }
        };
        self.list_edit(op, w, cx);
        true
    }
    pub fn list_shortcut(
        &mut self,
        key: &Keystroke,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.rows.is_empty() || !self.list_focus.is_focused(w) || self.dialog {
            return false;
        }
        match keys::chord(key).as_str() {
            "Ctrl+A" => {
                self.visible_range(0, self.rows.len().saturating_sub(1));
                cx.notify();
                return true;
            }
            "Escape" => {
                self.selection = Default::default();
                cx.notify();
                return true;
            }
            _ => false,
        }
    }
}
