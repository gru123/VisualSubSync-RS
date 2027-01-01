use super::*;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};

#[derive(Clone, Copy, PartialEq)]
enum Op {
    New,
    Delete,
    Split,
    Set,
    Paste,
    Vo,
    Wrap,
    InsertCut,
    RemoveCut,
    Marker,
}
use Op::*;
impl Op {
    fn changes_time(self) -> bool {
        matches!(self, New | Delete | Split | Set | Paste | Vo | Wrap)
    }
}

pub fn menu(
    view: &WeakEntity<Editor>,
    t: u64,
    mut m: PopupMenu,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Some(editor) = view.upgrade() else {
        return m;
    };
    let e = editor.read(cx);
    let track = wave_track::Track(e.nav.search.delivery);
    let at = track.hit(&e.rows, t).map(|i| &e.rows[i]);
    let selected = e.timeline.selection.is_some_and(|(a, b)| b - a >= 100);
    let text = !e.nav.mode.timing();
    let cut = e.near_cut(t);
    for (op, label, enabled, key) in [
        (New, "add_subtitle", selected, e.hint("wave_add")),
        (Delete, "delete_subtitle", at.is_some(), ""),
        (
            Split,
            "split_at_cursor",
            text && at.is_some_and(|r| t > r.0),
            e.hint("split_cursor"),
        ),
        (
            Set,
            "set_subtitle_time",
            selected && e.rows.get(e.index).is_some_and(|r| track.shows(r)),
            e.hint("wave_set"),
        ),
        (Paste, "paste_at_cursor", text, ""),
        (Vo, "create_from_vo", text && e.references[0].is_some(), ""),
        (
            Wrap,
            "wrap_around_scene_change",
            e.selection_cut().is_some(),
            "",
        ),
        (
            InsertCut,
            "insert_scene_change",
            e.media.is_some() && cut != Some(t),
            "",
        ),
        (RemoveCut, "delete_scene_change", cut.is_some(), ""),
        (Marker, "insert_karaoke_marker", text && at.is_some(), ""),
    ] {
        if op == InsertCut {
            m = m.separator();
        }
        let v = view.clone();
        let label = if key.is_empty() {
            tr(label).to_owned()
        } else {
            format!("{}     {key}", tr(label))
        };
        m = m.item(
            PopupMenuItem::new(label)
                .disabled(!enabled || (e.nav.mode.locked() && op.changes_time()))
                .on_click(move |_, w, cx| {
                    let _ = v.update(cx, |this, cx| this.wave_action(op, t, w, cx));
                }),
        );
    }
    let speech = view.clone();
    let available =
        !e.nav.mode.locked() && selected && e.audio.is_some() && !e.nav.mode.timing() && !e.loading;
    m = m.separator().item(
        PopupMenuItem::new(tr("transcribe_selection"))
            .disabled(!available)
            .on_click(move |_, w, cx| {
                let _ = speech.update(cx, |this, cx| this.open_clip_speech(w, cx));
            }),
    );
    let set = view.clone();
    let clear = view.clone();
    let current = e.timeline.narrator_footer;
    let label = if current.is_some() {
        tr("move_narrator_credits_here")
    } else {
        tr("set_narrator_credits_here")
    };
    m = m.separator().item(
        PopupMenuItem::new(format!("{} • {}", label, e.display_time(t))).on_click(
            move |_, _, cx| {
                let _ = set.update(cx, |this, cx| {
                    this.timeline.narrator_footer = Some(t);
                    cx.notify();
                });
            },
        ),
    );
    if let Some(time) = current {
        m = m.item(
            PopupMenuItem::new(format!(
                "{} • {}",
                tr("remove_narrator_credits_marker"),
                e.display_time(time)
            ))
            .on_click(move |_, _, cx| {
                let _ = clear.update(cx, |this, cx| {
                    this.timeline.narrator_footer = None;
                    cx.notify();
                });
            }),
        );
    }
    m
}
impl Editor {
    fn near_cut(&self, t: u64) -> Option<u64> {
        self.scenes
            .visible(t.saturating_sub(100), 201)
            .into_iter()
            .filter(|x| x.abs_diff(t) <= 100)
            .min_by_key(|x| x.abs_diff(t))
    }
    fn selection_cut(&self) -> Option<u64> {
        let (a, b) = self.timeline.selection?;
        self.scenes.visible(a, b - a).first().copied()
    }
    pub fn wave_binding(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let op = match id {
            "wave_add" => New,
            "wave_set" => Set,
            "split_cursor" => Split,
            "cut_add" => InsertCut,
            "cut_remove" => RemoveCut,
            "marker" => Marker,
            "wrap" => Wrap,
            "vo_create" => Vo,
            "paste_cursor" => Paste,
            _ => return false,
        };
        if self.nav.mode.timing() && matches!(op, Split | Marker | Paste | Vo) {
            return true;
        }
        if let Some(t) = self
            .timeline
            .cursor
            .or_else(|| self.timeline.selection.map(|s| s.0))
        {
            self.wave_action(op, t, w, cx);
        } else {
            self.message = tr("check_the_waveform_selection").into();
            cx.notify();
        }
        true
    }
    fn wave_action(&mut self, op: Op, t: u64, w: &mut Window, cx: &mut Context<Self>) {
        self.message.clear();
        if let Err(msg) = self.wave_edit(op, t, w, cx) {
            self.message = msg;
        }
        cx.notify();
    }
    fn wave_edit(
        &mut self,
        op: Op,
        t: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.nav.mode.locked() && op.changes_time() {
            return Ok(());
        }
        if matches!(op, InsertCut | RemoveCut) {
            let path = self.media.as_deref().ok_or(tr("no_video"))?;
            let at = if op == RemoveCut {
                self.near_cut(t).ok_or(tr("no_scene_change"))?
            } else {
                t
            };
            return self.scenes.change(path, at, op == RemoveCut);
        }
        let draft = self.draft(cx)?;
        let mut rows = self.rows.clone();
        if let Some(row) = rows.get_mut(self.index) {
            *row = draft.clone();
        }
        let sel = self.timeline.selection;
        let mut index = self.index;
        let track = wave_track::Track(self.nav.search.delivery);
        let hit = track.hit(&rows, t);
        let invalid = tr("check_the_waveform_selection");
        let mut add = Vec::new();
        match op {
            New | Set => {
                let (a, b) = sel.filter(|(a, b)| b - a >= 100).ok_or(invalid)?;
                if op == Set {
                    let row = rows
                        .get_mut(index)
                        .filter(|r| track.shows(r))
                        .ok_or(invalid)?;
                    (row.0, row.1) = (a, b);
                } else {
                    add.push(Cue(a, b, String::new(), None));
                }
            }
            Delete => {
                index = hit.ok_or(invalid)?;
                rows.remove(index);
                index = track.after_delete(&rows, index).unwrap_or_else(|| {
                    self.nav.search.delivery = None;
                    self.nav.search.filtered = None;
                    index.min(rows.len().saturating_sub(1))
                });
            }
            Split | Marker => {
                index = hit.ok_or(invalid)?;
                let row = &mut rows[index];
                let (a, b) = (row.0, row.1);
                if t - a < 10 || b - t < 10 {
                    return Err(invalid.into());
                }
                if op == Marker {
                    row.2 = wave_mouse::marker(&row.2, t - a, b - a).ok_or(invalid)?;
                } else {
                    let mut right = row.clone();
                    let cut = wave_mouse::word_boundary(&row.2, t - a, b - a);
                    right.2 = row.2[cut..].trim_start().to_owned();
                    row.2.truncate(cut);
                    row.2.truncate(row.2.trim_end().len());
                    right.0 = t;
                    row.1 = t;
                    rows.insert(index + 1, right);
                }
            }
            Paste => {
                let text = cx
                    .read_from_clipboard()
                    .and_then(|c| c.text())
                    .ok_or(tr("clipboard_is_empty"))?;
                if let Ok(mut block) =
                    srt::parse(&text).or_else(|_| Ass::parse(&text).map(|(_, r)| r))
                {
                    let first = block.first().ok_or(invalid)?.0;
                    project::shift(&mut block, t, first)?;
                    add = block;
                } else {
                    let text = text.replace("\r\n", "\n").trim().to_owned();
                    if text.is_empty() || text.contains("\n\n") || text.contains("-->") {
                        return Err(invalid.into());
                    }
                    add.push(Cue(t, t + sel.map_or(2000, |(a, b)| b - a), text, None));
                }
            }
            Vo => {
                let (a, b) = sel.unwrap_or((t, t + 1));
                let source = self.references[0].as_ref().ok_or(invalid)?;
                add.extend(
                    source
                        .rows
                        .iter()
                        .filter(|r| r.0 < b + self.tc && r.1 > a + self.tc)
                        .cloned(),
                );
                if add.is_empty() {
                    return Err(invalid.into());
                }
                project::shift(&mut add, 0, self.tc)?;
            }
            Wrap => {
                let (a, b) = sel.ok_or(invalid)?;
                let cut = self.selection_cut().ok_or(invalid)?;
                let left = track.hit(&rows, a);
                if let Some(i) = left {
                    if rows[i].0 + 10 > cut {
                        return Err(invalid.into());
                    }
                    rows[i].1 = cut;
                }
                let next = match left {
                    Some(i) => track.next(&rows, i),
                    None => track.hit(&rows, b.saturating_sub(1)),
                };
                if let Some(i) =
                    next.filter(|&i| i < rows.len() && rows[i].0 < b && rows[i].1 >= cut + 10)
                {
                    rows[i].0 = cut;
                }
            }
            _ => unreachable!(),
        }
        if !add.is_empty() {
            add.sort_by_key(|c| c.0);
            let mut first = None;
            for mut cue in add {
                let pos = rows.partition_point(|r| r.0 <= cue.0);
                cue.3 = rows
                    .get(pos.saturating_sub(1))
                    .and_then(|r| r.3.clone())
                    .or_else(|| self.ass.as_ref().map(Ass::blank_event));
                if let Some(e) = &mut cue.3 {
                    e.scene = false;
                }
                track.assign_new(&mut cue);
                first.get_or_insert(pos);
                rows.insert(pos, cue);
            }
            index = first.unwrap();
        }
        if rows == self.rows {
            return Ok(());
        }
        self.stop();
        if let Some(row) = self.rows.get_mut(self.index) {
            *row = draft;
        }
        self.checkpoint();
        self.rows = rows;
        self.index = index;
        self.selection = Default::default();
        self.timeline.selection = None;
        self.timeline.cursor = Some(if matches!(op, New | Set | Vo) {
            self.rows[index].0
        } else {
            t
        });
        self.video.invalidate();
        self.video.edge = self.timeline.cursor;
        self.refresh_filter();
        self.load(w, cx);
        if !self.rows.is_empty() {
            self.scroll_row(self.index);
        }
        w.focus(&self.list_focus, cx);
        Ok(())
    }
}
