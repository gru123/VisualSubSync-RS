use super::*;
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu, PopupMenuItem};
pub const MASK: u32 = (1 << TITLES.len()) - 1;
const TITLES: [&str; 20] = [
    "#",
    "start",
    "end",
    "text",
    "VO",
    "VO#2",
    "actor",
    "cps",
    "wpm",
    "duration",
    "gap_ms",
    "style",
    "position",
    "rating",
    "line",
    "pixels",
    "gap_frames",
    "balance",
    "RS",
    "fn.title",
];
const HINTS: [&str; TITLES.len()] = [
    "subtitle_number",
    "subtitle_start_time",
    "subtitle_end_time",
    "translated_subtitle_text",
    "first_reference_subtitle",
    "second_reference_subtitle",
    "character_or_speaker_name",
    "characters_per_second",
    "words_per_minute",
    "display_duration_in_seconds",
    "gap_to_the_next_subtitle_in_milliseconds",
    "subtitle_style_in_the_ass_file",
    "click_to_move_the_subtitle_to_the_top",
    "reading_speed_rating",
    "character_count_of_the_longest_line",
    "width_of_the_widest_line_in_pixels",
    "gap_to_the_next_subtitle_in_video_frames",
    "ratio_of_shortest_to_longest_line_length",
    "columns.rs_hint",
    "fn.hint",
];
fn available_column(id: usize, show: [bool; 4]) -> bool {
    match id {
        4 | 5 => show[id - 4],
        16 => show[3],
        11 => show[2],
        _ => true,
    }
}
fn colored(id: usize) -> bool {
    matches!(id, 7..=9 | 13..=15 | 17 | 18)
}
const LEGACY: [f32; TITLES.len()] = [
    38., 107., 107., 0., 0., 0., 88., 56., 76., 84., 96., 80., 76., 156., 62., 62., 106., 80., 56.,
    55.,
];
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Columns {
    #[serde(deserialize_with = "read_order")]
    order: Vec<usize>,
    #[serde(deserialize_with = "read_widths")]
    widths: [f32; TITLES.len()],
    #[serde(skip)]
    fitted: [f32; TITLES.len()],
    #[serde(skip)]
    cache: Vec<(u64, [f32; TITLES.len()])>,
    #[serde(default)]
    auto_layout: bool,
    #[serde(skip)]
    display: Vec<(usize, f32)>,
    #[serde(skip)]
    empty_hidden: u32,
    #[serde(skip)]
    horizontal: ScrollHandle,
    #[serde(skip)]
    target: Option<(usize, bool)>,
    #[serde(skip)]
    pub drag: Option<(usize, Pixels, bool, f32)>,
}
fn read_order<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<usize>, D::Error> {
    let mut ids = <Vec<usize> as serde::Deserialize>::deserialize(d)?;
    if ids.len() == 18
        && let Some(i) = ids.iter().position(|&id| id == 13)
    {
        ids.insert(i + 1, 18);
    }
    if ids.len() == 19 && !ids.contains(&19) {
        ids.insert(ids.iter().position(|&id| id == 3).unwrap_or(ids.len()), 19);
    }
    Ok(ids)
}
fn read_widths<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f32; TITLES.len()], D::Error> {
    let mut widths = <Vec<f32> as serde::Deserialize>::deserialize(d)?;
    if matches!(widths.len(), 18 | 19) {
        widths.resize(TITLES.len(), 0.);
    }
    widths
        .try_into()
        .map_err(|_| serde::de::Error::custom("invalid column count"))
}
fn rs(speed: f64) -> String {
    if speed.is_finite() {
        format!("{speed:.1}")
    } else {
        "∞".into()
    }
}
impl Default for Columns {
    fn default() -> Self {
        Self {
            // IDs 0–10 are persisted in existing visibility masks.
            order: vec![
                0, 1, 2, 11, 12, 6, 19, 3, 4, 5, 13, 18, 7, 8, 9, 14, 15, 10, 16, 17,
            ],
            widths: [0.; TITLES.len()],
            fitted: LEGACY,
            cache: Vec::new(),
            auto_layout: true,
            display: vec![],
            empty_hidden: 0,
            horizontal: Default::default(),
            drag: None,
            target: None,
        }
    }
}
impl Columns {
    pub fn migrate(&mut self) {
        if !self.auto_layout {
            for (width, old) in self.widths.iter_mut().zip(LEGACY) {
                if *width == old {
                    *width = 0.;
                }
            }
            self.auto_layout = true;
        }
    }
    pub fn valid(&self) -> bool {
        let mut ids = self.order.clone();
        ids.sort_unstable();
        ids.into_iter().eq(0..TITLES.len())
            && self
                .widths
                .iter()
                .all(|&width| width == 0. || (38.0..=3000.0).contains(&width))
    }

    // Before a document is opened, preview every column without clearing saved choices.
    fn visibility(&mut self, empty: bool, supported: [bool; 4], hidden: u32) -> ([bool; 4], u32) {
        if empty {
            ([true; 4], self.empty_hidden)
        } else {
            self.empty_hidden = 0;
            (supported, hidden)
        }
    }
    fn layout(&mut self, available: f32, show: [bool; 4], hidden: u32) -> f32 {
        let mut visible = self
            .order
            .iter()
            .copied()
            .filter(|&i| hidden & (1 << i) == 0)
            .filter(|&i| available_column(i, show))
            .collect::<Vec<_>>();
        if visible.is_empty() {
            visible.push(3);
        }
        let mut widths = self.widths;
        for &id in &visible {
            if widths[id] == 0. && !matches!(id, 3..=5) {
                widths[id] = self.fitted[id].max(38.);
            }
        }
        let fixed = visible.iter().map(|&i| widths[i]).sum::<f32>();
        let fluid = visible.iter().filter(|&&i| widths[i] == 0.).count().max(1);
        let remaining = ((available - fixed - 20.) / fluid as f32).max(145.);
        self.display = visible
            .into_iter()
            .map(|i| {
                (
                    i,
                    if widths[i] == 0. {
                        remaining
                    } else {
                        widths[i]
                    },
                )
            })
            .collect();
        self.display.iter().map(|x| x.1).sum::<f32>() + 20.
    }
    pub fn motion(&mut self, x: Pixels, finish: bool) {
        let Some((id, start, resize, width)) = self.drag else {
            return;
        };
        let dx = f32::from(x - start);
        if resize {
            self.widths[id] = (width + dx).clamp(38., 3000.);
        } else if dx.abs() > 4. {
            let mut cursor = 0.;
            let mut centers = vec![];
            for &(i, w) in &self.display {
                centers.push((i, cursor + w / 2.));
                cursor += w;
            }
            if let Some(&(_, center)) = centers.iter().find(|r| r.0 == id) {
                let target = centers
                    .iter()
                    .min_by(|a, b| {
                        (a.1 - center - dx)
                            .abs()
                            .total_cmp(&(b.1 - center - dx).abs())
                    })
                    .unwrap()
                    .0;
                let source = self.order.iter().position(|&i| i == id).unwrap();
                let dest = self.order.iter().position(|&i| i == target).unwrap();
                self.target = (source != dest).then_some((target, dest > source));
                if !finish {
                    return;
                }
                self.order.remove(source);
                self.order.insert(dest, id);
            }
        }
        self.target = None;
        if finish {
            self.drag = None;
        }
    }
}
impl Editor {
    pub(super) fn column_motion(&mut self, x: Pixels, finish: bool, cx: &mut Context<Self>) {
        let columns = &mut self.prefs.columns;
        let Some((id, _, resize, _)) = columns.drag else {
            return;
        };
        let old_index = columns.order.iter().position(|&i| i == id);
        columns.motion(x, finish);
        if finish && (resize || old_index != columns.order.iter().position(|&i| i == id)) {
            self.persist_settings(cx);
        } else {
            cx.notify();
        }
    }

    fn heading(&self, id: usize, width: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let title = if id == 19 {
            match self.nav.search.delivery {
                Some(true) => "FN ▾".into(),
                Some(false) => "S ▾".into(),
                None => tr(TITLES[id]).to_owned(),
            }
        } else {
            tr(TITLES[id]).to_owned()
        };
        let active = self.prefs.columns.drag.is_some_and(|d| d.0 == id);
        let mark = self.prefs.columns.target.filter(|t| t.0 == id);
        let title = match mark {
            Some((_, true)) => format!("→ {title}"),
            Some(_) => format!("← {title}"),
            None => title,
        };
        div()
            .when(active, |d| d.bg(rgb(0x465269)).text_color(rgb(0xffffff)))
            .when_some(mark, |d, (_, right)| {
                d.bg(rgb(0x214944))
                    .border_color(rgb(0x55efba))
                    .when(right, |d| d.border_r_4())
                    .when(!right, |d| d.border_l_4())
            })
            .flex()
            .flex_none()
            .items_center()
            .w(px(width))
            .h(px(32.))
            .child(
                div()
                    .id(("column", id))
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tr(HINTS[id])).build(w, cx)
                    })
                    .test_support()
                    .truncate()
                    .flex_1()
                    .pl_1()
                    .cursor_pointer()
                    .when(self.prefs.columns.drag.is_some_and(|d| d.0 == id), |d| {
                        d.text_color(cx.theme().success)
                    })
                    .child(title)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                            this.prefs.columns.drag = Some((id, e.position.x, false, width));
                            cx.notify();
                        }),
                    ),
            )
            .child(
                div()
                    .id(("resize", id))
                    .test_support()
                    .w(px(8.))
                    .h_full()
                    .cursor(CursorStyle::ResizeLeftRight)
                    .flex()
                    .justify_center()
                    .child(div().w(px(1.)).h_full().bg(cx.theme().border))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                            if e.click_count == 2 {
                                this.prefs.columns.drag = None;
                                this.prefs.columns.widths[id] = 0.;
                                this.persist_settings(cx);
                                return;
                            }
                            this.prefs.columns.drag = Some((id, e.position.x, true, width));
                            cx.notify();
                        }),
                    ),
            )
    }
    fn data_cell(
        &self,
        i: usize,
        id: usize,
        width: f32,
        stats: &metrics::Lines,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Cue(a, b, ref text, ref event) = self.rows[i];
        let w = if colored(id) { width } else { width - 5. };
        let delivery = self.nav.search.delivery;
        let conflict =
            || metrics::previous(&self.rows, i, delivery).is_some_and(|j| self.rows[j].1 > a);
        let selected = self.selection.contains(self.index, i);
        let (marker_bg, marker_fg) = if selected {
            (rgb(0xffedb5), rgb(0x302512))
        } else {
            (rgb(0x104aaa), rgb(0xffffff))
        };
        let nf = self.prefs.rules.timing(self.streams.fps.map(|r| r.ratio()));
        let review = matches!(id, 1 | 2)
            && nf.is_some_and(|nf| {
                let (cuts, visible) = self.scenes.plugin_data();
                visible && nf.near_cut(cuts, if id == 1 { a } else { b }, id == 2)
            });
        let time_color = if review {
            rgb(if selected {
                0xffedb5
            } else if self.prefs.light {
                0x925000
            } else {
                0xffbf55
            })
            .into()
        } else if selected {
            rgb(0xffffff).into()
        } else if self.prefs.light {
            cx.theme().foreground
        } else {
            cx.theme().success
        };
        let item = match id {
            0 => cell((i + 1).to_string(), w).text_color(if selected {
                time_color
            } else {
                cx.theme().muted_foreground
            }),
            1 if self.ass.is_some() => {
                let marked = event.as_ref().unwrap().scene;
                let conflict = conflict();
                return cell(self.display_time(a), width)
                    .id(("scene-start", i))
                    .test_support()
                    .h_full()
                    .flex()
                    .items_center()
                    .pl_1()
                    .cursor_pointer()
                    .text_color(if conflict {
                        cx.theme().danger
                    } else {
                        time_color
                    })
                    .when(marked, |d| d.bg(marker_bg).text_color(marker_fg))
                    .hover(|d| d.border_b_1().border_color(rgb(0x58abff)))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if this.selection.rows.len() > 1
                            || w.modifiers().shift
                            || w.modifiers().control
                        {
                            return;
                        }
                        if this.dialog {
                            return;
                        }
                        // Row mouse-down already validated and selected the cue.
                        if this.index == i
                            && this.ass.is_some()
                            && i < this.rows.len()
                            && this.draft(cx).is_ok()
                        {
                            this.checkpoint();
                            let e = this.rows[i].3.as_mut().unwrap();
                            e.scene = !e.scene;
                            this.message = if e.scene {
                                "scene_start_dialogue_list"
                            } else {
                                "scene_marker_removed"
                            }
                            .into();
                            cx.notify();
                        }
                    }))
                    .into_any_element();
            }
            1 => cell(self.display_time(a), w).text_color(if conflict() {
                cx.theme().danger
            } else {
                time_color
            }),
            2 => cell(self.display_time(b), w).text_color(time_color),
            3 => div()
                .w(px(w))
                .child(appearance::caption(text, !selected && self.prefs.light)),
            4 | 5 => div().w(px(w)).child(appearance::caption(
                &self.reference_text(id - 4, i),
                !selected && self.prefs.light,
            )),
            6 => {
                let name = event.as_ref().map(|e| e.actor.clone()).unwrap_or_default();
                let container = div()
                    .w(px(w))
                    .h_full()
                    .when(self.voices.uncertain(a, b), |d| d.bg(rgba(0xed990050)));
                if self.nav.mode.timing() || self.dialog {
                    return container.child(cell(name, w).truncate()).into_any_element();
                }
                let view = cx.weak_entity();
                let owner = view.clone();
                let trigger = ui_button(("actor-cell", i), cx)
                    .compact()
                    .accessibility_label(tr("select_actor"))
                    .w(px(w))
                    .h(px(self.row_height()))
                    .px_0()
                    .child(
                        div()
                            .w(px(w))
                            .h_full()
                            .flex()
                            .items_center()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                    // Modified clicks extend the row selection before the popover sees them.
                                    if e.modifiers.shift {
                                        this.visible_range(this.index, i);
                                    } else if e.modifiers.control {
                                        this.selection.toggle(this.index, i);
                                    } else {
                                        return;
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(self.prefs.fonts[1].clone())
                                    .text_size(px(self.prefs.sizes[1] as f32))
                                    .text_color(if selected {
                                        rgb(0xffffff).into()
                                    } else {
                                        cx.theme().foreground
                                    })
                                    .child(name),
                            )
                            .child(
                                gpui_kit::svg()
                                    .data(include_bytes!("../assets/toolbar/chevron.svg"))
                                    .size(px(12.))
                                    .flex_none()
                                    .text_color(if selected {
                                        rgb(0xffffff).into()
                                    } else {
                                        cx.theme().foreground
                                    }),
                            ),
                    )
                    .dropdown_menu(move |menu, _, cx| Self::actor_choices(&view, menu, cx))
                    .on_open_change(move |open, w, cx| {
                        if *open {
                            let _ = owner.update(cx, |this, cx| {
                                if i < this.rows.len() && !this.selection.contains(this.index, i) {
                                    this.run(Select(i), w, cx);
                                }
                            });
                        }
                    });
                return container.child(trigger).into_any_element();
            }
            7 => {
                let rules = &self.prefs.rules;
                let v = rules.guide(self.prefs.dictionary.code).map_or_else(
                    || metrics::cps(&self.rows, i, self.prefs.ignore, delivery),
                    |g| g.measure(&metrics::clean(text, 0), b - a).0,
                );
                let limit = rules.limits(self.prefs.dictionary.code).cps;
                appearance::score(format!("{v:.1}"), w, appearance::speed(v))
                    .when(limit > 0 && v > limit as f64, |d| d.bg(rgb(0xff7777)))
            }
            8 => {
                let v = appearance::wpm(text, b - a, self.prefs.ignore);
                let limit = self.prefs.rules.max_wpm;
                appearance::score(format!("{v:.1}"), w, appearance::speed(v / 10.))
                    .when(limit > 0 && v > limit as f64, |d| d.bg(rgb(0xff7777)))
            }
            9 => appearance::score(
                format!("{:.3}", (b - a) as f64 / 1000.),
                w,
                appearance::duration(b - a),
            )
            .when(
                nf.map_or_else(
                    || self.prefs.rules.duration_warning(b - a),
                    |nf| {
                        let jp = self
                            .prefs
                            .rules
                            .guide(self.prefs.dictionary.code)
                            .is_some_and(|g| g.code == "ja");
                        nf.too_short(b - a, jp) || b - a > crate::nf::guides::MAX_MS
                    },
                ),
                |d| d.bg(rgb(0xff7777)),
            ),
            10 | 16 => {
                let gap = metrics::next_start(&self.rows, i, delivery)
                    .map(|start| start as i64 - b as i64);
                let value = if id == 16 {
                    gap.zip(self.streams.fps)
                        .map(|(ms, fps)| metrics::frames(ms, fps.ratio()))
                } else {
                    gap
                };
                cell(
                    value.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
                    w,
                )
                .when(
                    gap.is_some_and(|ms| {
                        nf.map_or(ms < self.prefs.rules.min_gap as i64, |nf| {
                            nf.gap_warning(ms)
                        })
                    }),
                    |d| d.text_color(cx.theme().danger),
                )
            }
            11 => cell(
                event.as_ref().map(|e| e.style.clone()).unwrap_or_default(),
                w,
            ),
            12 => {
                return cell(tr(if stats.top { "top" } else { "bottom" }), width)
                    .id(("position", i))
                    .test_support()
                    .h_full()
                    .flex()
                    .items_center()
                    .pl_1()
                    .cursor_pointer()
                    .when(stats.top, |d| d.bg(marker_bg).text_color(marker_fg))
                    .on_click(cx.listener(move |this, event: &ClickEvent, w, cx| {
                        if event.modifiers().shift
                            || event.modifiers().control
                            || this.selection.rows.len() > 1
                            || this.dialog
                        {
                            return;
                        }
                        if this.index == i && i < this.rows.len() {
                            this.list_edit(list_edit::Edit::ToggleTop, w, cx)
                        }
                    }))
                    .into_any_element();
            }
            13 | 18 => {
                let (label, index, speed) =
                    metrics::rating(&self.rows, i, stats, self.prefs.ignore, delivery);
                appearance::score(
                    if id == 18 {
                        rs(speed)
                    } else {
                        tr(label).into()
                    },
                    w,
                    appearance::PALETTE[index],
                )
            }
            14 => {
                let rules = &self.prefs.rules;
                let n = rules.guide(self.prefs.dictionary.code).map_or_else(
                    || stats.longest as f64,
                    |g| g.measure(&metrics::clean(text, 0), b - a).1,
                );
                let limit = rules.limits(self.prefs.dictionary.code).line;
                appearance::score(
                    n.to_string(),
                    w,
                    appearance::PALETTE
                        [[2, 5, 10, 20, 30, 35, 37, 40].partition_point(|&limit| n > limit as f64)],
                )
                .when(limit > 0 && n > limit as f64, |d| d.bg(rgb(0xff7777)))
            }
            15 => {
                if let Some(n) = stats.pixels {
                    appearance::score(
                        n.to_string(),
                        w,
                        appearance::PALETTE[[25, 61, 123, 245, 368, 429, 454, 500]
                            .partition_point(|&limit| n > limit)],
                    )
                } else {
                    cell("—", w)
                }
            }
            17 => {
                let ratio = stats.balance;
                let index =
                    4 + [0.750, 0.500, 0.250, 0.125].partition_point(|&limit| ratio < limit);
                appearance::score(
                    format!("{}%", (ratio * 100.).round() as u32),
                    w,
                    appearance::PALETTE[index],
                )
            }
            19 => {
                let owner = cx.weak_entity();
                let state = self.rows[i].delivery();
                let label = match state {
                    Delivery::Regular => "—",
                    Delivery::Both => "FN",
                    Delivery::ForcedOnly => "FN*",
                };
                return ui_button(("fn-cell", i), cx)
                    .compact()
                    .w(px(w))
                    .h(px(self.row_height()))
                    .px_0()
                    .label(label)
                    .tooltip(tr("fn.hint"))
                    .dropdown_menu(move |mut menu, _, _| {
                        for (value, title) in [
                            (Delivery::Regular, "fn.regular"),
                            (Delivery::Both, "fn.both"),
                            (Delivery::ForcedOnly, "fn.only"),
                        ] {
                            let owner = owner.clone();
                            menu = menu.item(
                                PopupMenuItem::new(tr(title))
                                    .checked(value == state)
                                    .on_click(move |_, w, cx| {
                                        let _ = owner
                                            .update(cx, |v, cx| v.set_delivery(i, value, w, cx));
                                    }),
                            );
                        }
                        menu
                    })
                    .into_any_element();
            }
            _ => unreachable!(),
        };
        item.truncate().into_any_element()
    }
    fn fit_columns(&mut self, w: &Window) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let p = &self.prefs;
        let fps = self.streams.fps.map(|rate| rate.ratio());
        let pixels = p.hidden & (1 << 15) == 0;
        let delivery = self.nav.search.delivery;
        let guide = p.rules.guide(p.dictionary.code);
        let mut context = DefaultHasher::new();
        (
            &p.fonts[1],
            p.sizes[1],
            p.ignore,
            p.frames,
            fps,
            pixels,
            p.language as u8,
            delivery,
            guide.map(|g| g.code),
        )
            .hash(&mut context);
        let mut cache = std::mem::take(&mut self.prefs.columns.cache);
        let p = &self.prefs;
        cache.truncate(self.rows.len());
        let mut style = w.text_style();
        let mut widths = TITLES.map(|name| {
            let title = tr(name);
            let line = w.text_system().shape_line(
                title.into(),
                px(14.),
                &[style.to_run(title.len())],
                None,
            );
            (f32::from(line.width()).ceil() + 16.).max(38.)
        });
        widths[19] = widths[19].max(62.);
        style.font_family = p.fonts[1].clone().into();
        let mut measured = std::collections::HashMap::<String, f32>::new();
        let mut previous = 0;
        for (i, Cue(a, b, text, event)) in self.rows.iter().enumerate() {
            if delivery.is_some_and(|f| !self.rows[i].delivery().includes(f)) {
                if i == cache.len() {
                    cache.push((0, [0.; TITLES.len()]));
                }
                continue;
            }
            // CPS and rating depend on the preceding chain of overlapping subtitles.
            let mut key = context.clone();
            if metrics::previous(&self.rows, i, delivery).is_some_and(|j| self.rows[j].1 > *a) {
                previous.hash(&mut key);
            }
            let next = metrics::next_start(&self.rows, i, delivery);
            let actor = event.as_ref().map_or("", |e| e.actor.as_str());
            let style_name = event.as_ref().map_or("", |e| e.style.as_str());
            (i, a, b, text, actor, style_name, next).hash(&mut key);
            previous = key.finish();
            if cache.get(i).map(|row| row.0) != Some(previous) {
                let mut row = [0.; TITLES.len()];
                let mut add = |id: usize, value: String| {
                    if value.is_empty() {
                        return;
                    }
                    let value = if value.contains('\n') {
                        value.replace('\n', " ")
                    } else {
                        value
                    };
                    let width = *measured.entry(value).or_insert_with_key(|s| {
                        let line = w.text_system().shape_line(
                            s.clone().into(),
                            px(p.sizes[1] as f32),
                            &[style.to_run(s.len())],
                            None,
                        );
                        f32::from(line.width()).ceil() + 12.
                    });
                    row[id] = width;
                };
                let stats = metrics::measure_lines(text, p.ignore, |line| {
                    if pixels {
                        pixel_width::width(line, w)
                    } else {
                        None
                    }
                });
                let duration = b - a;
                let gap = next.map(|start| start as i64 - *b as i64);
                let number =
                    |n: Option<i64>| n.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
                add(0, (i + 1).to_string());
                add(1, self.display_time(*a));
                add(2, self.display_time(*b));
                add(6, actor.into());
                add(
                    7,
                    format!(
                        "{:.1}",
                        guide.map_or_else(
                            || metrics::cps(&self.rows, i, p.ignore, delivery),
                            |g| g.measure(&metrics::clean(text, 0), duration).0
                        )
                    ),
                );
                add(
                    8,
                    format!("{:.1}", appearance::wpm(text, duration, p.ignore)),
                );
                add(9, format!("{:.3}", duration as f64 / 1000.));
                add(10, number(gap));
                add(11, style_name.into());
                add(12, tr(if stats.top { "top" } else { "bottom" }).into());
                let (rating, _, speed) = metrics::rating(&self.rows, i, &stats, p.ignore, delivery);
                add(13, tr(rating).into());
                add(18, rs(speed));
                add(14, stats.longest.to_string());
                add(
                    15,
                    stats
                        .pixels
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "—".into()),
                );
                add(
                    16,
                    number(gap.zip(fps).map(|(ms, rate)| metrics::frames(ms, rate))),
                );
                add(17, format!("{}%", (stats.balance * 100.).round() as u32));
                row[6] += 14.;
                if i == cache.len() {
                    cache.push((previous, row));
                } else {
                    cache[i] = (previous, row);
                }
            }
            for (width, &value) in widths.iter_mut().zip(&cache[i].1) {
                *width = width.max(value);
            }
        }
        self.prefs.columns.cache = cache;
        self.prefs.columns.fitted = widths;
    }
    pub fn table(&mut self, w: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        self.fit_columns(w);
        let available = f32::from(w.viewport_size().width);
        let refs = self.references.each_ref().map(Option::is_some);
        let empty = !self.loaded
            && self.rows.is_empty()
            && self.nav.project.is_none()
            && self.prefs.source.is_none()
            && self.ass.is_none()
            && !refs.contains(&true);
        let (supported, hidden) = self.prefs.columns.visibility(
            empty,
            [
                refs[0],
                refs[1],
                self.ass.is_some(),
                self.streams.fps.is_some(),
            ],
            self.prefs.hidden,
        );
        let width = self.prefs.columns.layout(available, supported, hidden);
        let visible = self
            .prefs
            .columns
            .display
            .iter()
            .map(|r| r.0)
            .collect::<Vec<_>>();
        let order = self.prefs.columns.order.clone();
        let view = cx.entity().downgrade();
        let header = div()
            .id("column-header")
            .text_size(px(14.))
            .test_support()
            .flex()
            .flex_none()
            .bg(cx.theme().secondary)
            .text_color(if self.prefs.light {
                cx.theme().foreground
            } else {
                cx.theme().muted_foreground
            })
            .children(
                self.prefs
                    .columns
                    .display
                    .iter()
                    .map(|&(id, width)| self.heading(id, width, cx)),
            )
            .context_menu(move |mut m, window, cx| {
                m = m
                    .scrollable(true)
                    .max_h(window.viewport_size().height - px(64.));
                if !empty {
                    m = delivery::view_menu(&view, m, cx);
                    for (forced, title) in [(false, "fn.full"), (true, "fn.track")] {
                        let v = view.clone();
                        m = m.item(
                            PopupMenuItem::new(format!(
                                "{} · {} (SRT / TTML / IMSC)",
                                tr("save_as"),
                                tr(title)
                            ))
                            .on_click(move |_, w, cx| {
                                let _ = v.update(cx, |v, cx| v.export_delivery(forced, w, cx));
                            }),
                        );
                    }
                    m = m.separator();
                }
                for &id in &order {
                    let label = tr(TITLES[id]);
                    if !available_column(id, supported) {
                        continue;
                    }
                    let v = view.clone();
                    let checked = visible.contains(&id);
                    m = m.item(
                        PopupMenuItem::new(label)
                            .checked(checked)
                            .disabled(checked && visible.len() == 1)
                            .on_click(move |_, _, cx| {
                                let _ = v.update(cx, |this, cx| {
                                    let mask = if empty {
                                        &mut this.prefs.columns.empty_hidden
                                    } else {
                                        &mut this.prefs.hidden
                                    };
                                    if checked {
                                        *mask |= 1 << id;
                                    } else {
                                        *mask &= !(1 << id);
                                    }
                                    if empty {
                                        cx.notify();
                                    } else {
                                        this.persist_settings(cx);
                                    }
                                });
                            }),
                    );
                }
                for (slot, title) in ["close_reference", "close_second_reference"]
                    .into_iter()
                    .enumerate()
                {
                    if refs[slot] {
                        let v = view.clone();
                        m = m.item(PopupMenuItem::new(tr(title)).on_click(move |_, w, cx| {
                            let _ = v.update(cx, |this, cx| this.run(RemoveReference(slot), w, cx));
                        }));
                    }
                }
                let reset = view.clone();
                let v = view.clone();
                m.separator()
                    .item(
                        PopupMenuItem::new(tr("reset_column_widths_and_order")).on_click(
                            move |_, _, cx| {
                                let _ = reset.update(cx, |this, cx| {
                                    this.prefs.columns = Columns::default();
                                    this.persist_settings(cx)
                                });
                            },
                        ),
                    )
                    .item(
                        PopupMenuItem::new(tr("show_all_columns")).on_click(move |_, _, cx| {
                            let _ = v.update(cx, |this, cx| {
                                if empty {
                                    this.prefs.columns.empty_hidden = 0;
                                    cx.notify();
                                } else {
                                    this.prefs.hidden = 0;
                                    this.persist_settings(cx);
                                }
                            });
                        }),
                    )
            });
        let list = uniform_list(
            "cues",
            self.nav
                .search
                .filtered
                .as_ref()
                .map_or(self.rows.len(), Vec::len),
            cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                let pixels = this.prefs.columns.display.iter().any(|&(id, _)| id == 15);
                range
                    .filter_map(|i| match &this.nav.search.filtered {
                        Some(ids) => ids.get(i).copied(),
                        None => Some(i),
                    })
                    .filter(|&i| i < this.rows.len())
                    .map(|i| {
                        let view = cx.entity().downgrade();
                        let selected = this.selection.contains(this.index, i);
                        let cue = &this.rows[i];
                        let stats = metrics::measure_lines(&cue.2, this.prefs.ignore, |line| {
                            if pixels {
                                pixel_width::width(line, window)
                            } else {
                                None
                            }
                        });
                        let voice = if this.prefs.panel {
                            None
                        } else {
                            this.voices.highlight(cue.0, cue.1)
                        };
                        div()
                            .flex()
                            .items_center()
                            .id(i)
                            .test_support()
                            .w_full()
                            .h(px(this.row_height()))
                            .font_family(this.prefs.fonts[1].clone())
                            .text_size(px(this.prefs.sizes[1] as f32))
                            .line_height(px(this.row_height() - 4.))
                            .cursor_pointer()
                            .when(selected, |d| d.text_color(rgb(0xffffff)))
                            .bg(if selected {
                                rgb(0x075eb8).into()
                            } else if i % 2 == 0 {
                                cx.theme().background
                            } else {
                                cx.theme().list_even
                            })
                            .when_some(voice.filter(|_| !selected), |d, c| {
                                d.bg(rgba((c << 8) | if i == this.index { 0x80 } else { 0x36 }))
                                    .border_color(rgb(c))
                                    .when(i == this.index, |d| d.border_b_1())
                            })
                            .when(!selected && voice.is_none(), |d| {
                                let color = cx.theme().list_hover;
                                d.hover(move |d| d.bg(color))
                            })
                            .children(this.prefs.columns.display.iter().map(|&(id, width)| {
                                div()
                                    .w(px(width))
                                    .when(
                                        !colored(id)
                                            && id != 12
                                            && !(id == 1 && this.ass.is_some()),
                                        |d| d.pl_1(),
                                    )
                                    .when(
                                        colored(id) || id == 12 || id == 1 && this.ass.is_some(),
                                        |d| d.h_full(),
                                    )
                                    .flex_none()
                                    .overflow_hidden()
                                    .child(this.data_cell(i, id, width, &stats, cx))
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, w, cx| {
                                    if this.dialog {
                                        return;
                                    }
                                    if e.modifiers.shift {
                                        this.visible_range(this.index, i)
                                    } else if e.modifiers.control {
                                        this.selection.toggle(this.index, i)
                                    } else {
                                        this.run(Select(i), w, cx)
                                    }
                                    this.selection.dragging = !e.modifiers.control
                                        && (e.modifiers.shift || this.index == i);
                                    cx.notify()
                                }),
                            )
                            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                                if this.selection.dragging
                                    && e.pressed_button == Some(MouseButton::Left)
                                {
                                    let lo = this.index.min(i);
                                    let hi = this.index.max(i);
                                    if this.selection.rows.first() != Some(&lo)
                                        || this.selection.rows.last() != Some(&hi)
                                    {
                                        this.visible_range(this.index, i);
                                        cx.notify()
                                    }
                                }
                            }))
                            .context_menu(move |menu, w, cx| list_menu::menu(&view, i, menu, w, cx))
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        let body = if self.rows.is_empty() {
            let locked = self.nav.mode.locked();
            let view = cx.entity().downgrade();
            div()
                .id("empty-list")
                .size_full()
                .context_menu(move |menu, _, _| {
                    let view = view.clone();
                    menu.item(
                        PopupMenuItem::new(tr("add_subtitle"))
                            .disabled(locked)
                            .on_click(move |_, w, cx| {
                                let _ = view.update(cx, |this, cx| this.run(Add, w, cx));
                            }),
                    )
                })
                .into_any_element()
        } else {
            list.into_any_element()
        };
        div()
            .id("list-pane")
            .test_support()
            .size_full()
            .relative()
            .overflow_hidden()
            .track_focus(&self.list_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, w, cx| w.focus(&this.list_focus, cx)),
            )
            .child(
                div()
                    .id("table-scroll")
                    .size_full()
                    .overflow_x_scroll()
                    .track_scroll(&self.prefs.columns.horizontal)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .h_full()
                            .w(px(width))
                            .flex_none()
                            .when(width > available, |d| d.pb_3())
                            .child(header)
                            .child(div().flex_1().min_h_0().child(body)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(32.))
                    .bottom(px(if width > available { 12. } else { 0. }))
                    .right_0()
                    .w(px(12.))
                    .child(Scrollbar::vertical(&self.scroll).mode(ScrollbarMode::Always)),
            )
            .when(width > available, |d| {
                d.child(
                    Scrollbar::horizontal(&self.prefs.columns.horizontal)
                        .mode(ScrollbarMode::Always),
                )
            })
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn auto_widths_preserve_manual_sizes_and_share_remaining_space() {
        let mut c = super::Columns::default();
        c.auto_layout = false;
        c.widths = super::LEGACY;
        c.widths[1] = 150.;
        c.migrate();
        c.fitted[0] = 70.;
        c.fitted[3] = 999.;
        c.layout(900., [true; 4], super::MASK & !0b111011);
        assert_eq!(
            c.display,
            vec![(0, 70.), (1, 150.), (3, 220.), (4, 220.), (5, 220.)]
        );
        c.fitted[0] = 40.;
        c.layout(900., [true; 4], super::MASK & !0b111011);
        assert_eq!(c.display[2], (3, 230.));
    }
    #[test]
    fn saved_layout_is_validated() {
        let mut c = super::Columns::default();
        assert!(c.valid());
        c.order.swap(3, 5);
        c.widths[4] = 411.;
        assert!(c.valid());
        c.widths[0] = -1.;
        assert!(!c.valid());
        c.widths[0] = 38.;
        c.order[0] = c.order[1];
        assert!(!c.valid());
    }
    #[test]
    fn resized_reference_survives_visibility_changes() {
        let mut c = super::Columns::default();
        c.layout(1920., [true; 4], 0);
        let width = c.display.iter().find(|r| r.0 == 5).unwrap().1;
        c.drag = Some((5, super::px(100.), true, width));
        c.motion(super::px(160.), true);
        c.layout(1100., [false; 4], 0);
        assert!(c.display.iter().all(|r| r.0 != 5));
        c.layout(1600., [false, true, false, false], 0);
        assert_eq!(c.display.iter().find(|r| r.0 == 5).unwrap().1, width + 60.);
        assert_eq!(c.widths[4], 0.);
    }
    #[test]
    fn legacy_layout_gets_reading_speed() {
        let mut data = serde_json::to_value(super::Columns::default()).unwrap();
        data["order"]
            .as_array_mut()
            .unwrap()
            .retain(|id| id != 18 && id != 19);
        data["widths"].as_array_mut().unwrap().truncate(18);
        data["widths"][7] = serde_json::json!(92.);
        let c: super::Columns = serde_json::from_value(data).unwrap();
        assert!(c.valid());
        assert_eq!(c.widths[7], 92.);
        assert!(c.order.windows(2).any(|pair| pair == [13, 18]));
    }
    #[test]
    fn fn_column_migrates_existing_order() {
        let mut data = serde_json::to_value(super::Columns::default()).unwrap();
        data["order"].as_array_mut().unwrap().retain(|id| id != 19);
        data["widths"].as_array_mut().unwrap().truncate(19);
        data["widths"][18] = serde_json::json!(87.);
        let c: super::Columns = serde_json::from_value(data).unwrap();
        assert!(c.valid());
        assert_eq!(c.widths[18], 87.);
        assert!(c.order.windows(2).any(|p| p == [19, 3]));
    }
    #[test]
    fn saved_columns_round_trip() {
        let mut c = super::Columns::default();
        c.order.swap(1, 6);
        c.widths[3] = 467.5;
        c.drag = Some((1, super::px(40.), true, 107.));
        let data = serde_json::to_value(&c).unwrap();
        assert_eq!(data.as_object().unwrap().len(), 3);
        let restored: super::Columns = serde_json::from_value(data).unwrap();
        assert!(restored.valid() && restored.drag.is_none());
        assert_eq!(restored.order, c.order);
        assert_eq!(restored.widths, c.widths);
    }
    #[test]
    fn empty_preview_and_document_columns() {
        let mut c = super::Columns::default();
        let hidden = 1 << 15;
        let (show, mask) = c.visibility(true, [false; 4], hidden);
        c.layout(1920., show, mask);
        assert_eq!(c.display.len(), super::TITLES.len());
        c.empty_hidden = 1 << 3;
        let (show, mask) = c.visibility(false, [false; 4], hidden);
        c.layout(1920., show, mask);
        let ids = c.display.iter().map(|r| r.0).collect::<Vec<_>>();
        assert!(ids.contains(&3) && ids.contains(&6));
        assert!([4, 5, 11, 15, 16].iter().all(|id| !ids.contains(id)));
        let (show, mask) = c.visibility(false, [true, false, true, true], hidden);
        c.layout(1920., show, mask);
        assert!(
            [4, 11, 16]
                .iter()
                .all(|id| c.display.iter().any(|r| r.0 == *id))
        );
        assert_eq!(c.visibility(true, [false; 4], hidden).1, 0);
    }
    #[test]
    fn visibility() {
        let mut c = super::Columns::default();
        c.layout(1920., [true; 4], 0);
        let mut ids: Vec<_> = c.display.iter().map(|r| r.0).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..super::TITLES.len()).collect::<Vec<_>>());
        c.layout(1120., [false; 4], (1 << 16) | (1 << 17));
        assert!(
            c.display
                .iter()
                .all(|&(id, _)| !matches!(id, 4 | 5 | 11 | 16 | 17))
        );
        assert!(c.display.iter().any(|&(id, _)| id == 12));
        c.layout(1120., [false, false, false, true], 0);
        assert!(c.display.iter().any(|r| r.0 == 6));
        assert!(!c.display.iter().any(|r| r.0 == 11));
        c.layout(1120., [true; 4], super::MASK);
        assert_eq!(c.display[0].0, 3);
    }
    #[test]
    fn reorder_preview() {
        let mut c = super::Columns::default();
        c.layout(1500., [true; 4], 0);
        c.drag = Some((11, super::px(100.), false, 80.));
        c.motion(super::px(188.), false);
        assert_eq!(c.target, Some((12, true)));
        assert_eq!(c.order[3], 11);
        c.motion(super::px(188.), true);
        assert_eq!(c.order[4], 11);
        assert!(c.target.is_none() && c.drag.is_none());
    }
}
