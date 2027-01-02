use super::wave_track::Track;
use super::{ActionKind::Edge, Editor};
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::{prelude::*, *};
use std::{cell::Cell, rc::Rc, sync::Arc};
use vss_dark::audio::{Peak, STEP, peak};

pub struct Timeline {
    pub selection: Option<(u64, u64)>,
    pub cursor: Option<u64>,
    pub narrator_footer: Option<u64>,
    pub samples: Arc<[Peak]>,
    pub summary: Arc<[Peak]>,
    pub normalization: f32,
    pub offset: Option<u64>,
    pub zoom: Option<u64>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            samples: Arc::default(),
            summary: Arc::default(),
            offset: None,
            selection: None,
            cursor: None,
            narrator_footer: None,
            zoom: None,
            normalization: 1.,
        }
    }
}
impl Timeline {
    pub fn silence_start(&self, at: u64, forward: bool) -> Option<u64> {
        let samples = &self.samples;
        let silent = |i: usize| samples[i].amplitude() < 328;
        let start = |i: usize| silent(i) && (i == 0 || !silent(i - 1));
        let index = if forward {
            ((at / STEP + 1) as usize..samples.len()).find(|&i| start(i))
        } else {
            (0..samples.len().min(at.div_ceil(STEP) as usize))
                .rev()
                .find(|&i| start(i))
        }?;
        Some(index as u64 * STEP)
    }

    pub fn duration(&self) -> u64 {
        self.samples.len() as u64 * STEP
    }
    pub fn range(&self, a: u64, b: u64) -> (u64, u64) {
        if let Some(start) = self.offset {
            return (start, self.zoom.unwrap_or(12000));
        }
        let span = self.zoom.unwrap_or_else(|| (b - a + 4000).max(12000));
        let start = ((a + b) / 2).saturating_sub(span / 2);
        (
            if self.duration() >= b {
                start.min(self.duration().saturating_sub(span))
            } else {
                start
            },
            span,
        )
    }
    pub fn seek(&mut self, center: u64) {
        let span = self.zoom.unwrap_or(12000);
        self.offset = Some(
            center
                .saturating_sub(span / 2)
                .min(self.duration().saturating_sub(span)),
        );
    }
}

impl Drag {
    pub fn button(self) -> MouseButton {
        if matches!(self, Self::Scroll { .. }) {
            MouseButton::Middle
        } else {
            MouseButton::Left
        }
    }
}
#[derive(Clone, Copy)]
pub enum Drag {
    Select {
        anchor: u64,
        pressed: Pixels,
        width: f32,
        start: u64,
        span: u64,
    },
    Scroll {
        pressed: Pixels,
        width: f32,
        start: u64,
        span: u64,
    },
    Pan {
        origin: Pixels,
        travel: f32,
        limit: u64,
    },
    Edge {
        pressed: Pixels,
        origin: Pixels,
        width: f32,
        start: u64,
        span: u64,
        end: bool,
        ms: u64,
        index: usize,
    },
}
fn slider(width: f32, total: u64, start: u64, span: u64) -> (f32, f32) {
    let thumb = (width * span as f32 / total.max(1) as f32)
        .max(28.)
        .min(width);
    let limit = total.saturating_sub(span);
    (
        (width - thumb) * start.min(limit) as f32 / limit.max(1) as f32,
        thumb,
    )
}
impl Editor {
    pub fn view_range(&self, a: u64, b: u64) -> (u64, u64) {
        if let Some(Drag::Edge { start, span, .. }) = self.drag {
            (start, span)
        } else {
            self.timeline.range(a, b)
        }
    }
    pub fn move_wave(&mut self, x: Pixels, finish: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag else { return };
        match drag {
            Drag::Select {
                anchor,
                pressed,
                width,
                start,
                span,
            } => {
                let dx = f32::from(x - pressed);
                let t = anchor
                    .saturating_add_signed((dx as f64 * span as f64 / width as f64).round() as i64)
                    .clamp(start, start + span)
                    .min(self.timeline.duration());
                self.timeline.selection =
                    (dx.abs() >= 3. && anchor != t).then_some((anchor.min(t), anchor.max(t)));
            }
            Drag::Scroll {
                pressed,
                width,
                start,
                span,
            } => {
                let pages = f32::from(pressed - x) / width;
                self.timeline.offset = Some(super::wave_mouse::pan(
                    start,
                    span,
                    self.timeline.duration(),
                    pages as f64,
                ));
            }
            Drag::Pan {
                origin,
                travel,
                limit,
            } => {
                self.timeline.offset = Some(
                    ((f32::from(x - origin) / travel.max(1.)).clamp(0., 1.) as f64 * limit as f64)
                        .round() as u64,
                );
            }
            Drag::Edge {
                pressed,
                origin,
                width,
                start,
                span,
                end,
                index,
                ..
            } => {
                if f32::from(x - pressed).abs() < 3. {
                    if finish {
                        self.drag = None;
                        cx.notify();
                    }
                    return;
                }
                let track = Track(self.nav.search.delivery);
                if !self.rows.get(index).is_some_and(|c| track.shows(c)) {
                    self.drag = None;
                    return;
                }
                if index != self.index {
                    self.run(super::Select(index), w, cx);
                    if index != self.index {
                        self.drag = None;
                        return;
                    }
                    self.timeline.offset = Some(start);
                    self.timeline.zoom = Some(span);
                }
                let Some(cue) = self.rows.get(index) else {
                    self.drag = None;
                    return;
                };
                let t = start
                    + ((f32::from(x - origin) / width).clamp(0., 1.) as f64 * span as f64).round()
                        as u64;
                let (mut lo, mut hi) = if end {
                    (cue.0 + 1, 35_999_999_999)
                } else {
                    (0, cue.1 - 1)
                };
                if self.prefs.wave.prevent_overlap {
                    let gap = self.prefs.rules.gap_ms(self.streams.fps.map(|r| r.ratio()));
                    if end {
                        if let Some(next) = track.next(&self.rows, index) {
                            hi = self.rows[next].0.saturating_sub(gap);
                        }
                    } else if let Some(stop) = track.prior_end(&self.rows, index) {
                        lo = stop.saturating_add(gap);
                    }
                }
                let mut t = t;
                if !w.modifiers().control {
                    let radius = (6. * span as f64 / width.max(1.) as f64).round() as u64;
                    if let Some(nf) = self.prefs.rules.timing(self.streams.fps.map(|r| r.ratio())) {
                        let (cuts, visible) = self.scenes.plugin_data();
                        if visible {
                            if let Some(target) = nf.snap(cuts, t, end, radius, lo, hi) {
                                t = target;
                            } else if nf.near_cut(cuts, t, end) {
                                t = if end { cue.1 } else { cue.0 };
                            }
                        }
                    } else if self.prefs.wave.zones {
                        let rate = self.streams.fps.map(|r| r.ratio());
                        let offsets = super::wave_mouse::offsets_ms(
                            self.prefs.sc_offsets, self.prefs.sc_frames, rate,
                        );
                        let (cuts, visible) = self.scenes.plugin_data();
                        if visible {
                            let radius = if self.prefs.wave.snap_scene { radius } else { 0 };
                            t = super::wave_mouse::preset_edge(
                                cuts, t, end, radius, offsets,
                                self.prefs.rules.gap_ms(rate), (lo, hi),
                            ).unwrap_or(t);
                        }
                    } else if self.prefs.wave.snap_scene {
                        let cuts = self.scenes.visible(t.saturating_sub(radius), 2 * radius + 1);
                        t = super::wave_mouse::nearest_cut(t, radius, &cuts);
                    }
                }
                let fps = if self.ass.is_none() {
                    self.streams.fps
                } else {
                    None
                };
                let ms = vss_dark::media::bounded_edge(t, lo, hi, fps).unwrap_or(if end {
                    cue.1
                } else {
                    cue.0
                });
                if finish {
                    self.drag = None;
                    if ms != if end { cue.1 } else { cue.0 } {
                        self.run(Edge(ms, end), w, cx);
                        if span == self.timeline.zoom.unwrap_or(12000) {
                            self.timeline.offset = Some(start);
                        }
                    }
                } else if let Some(Drag::Edge { ms: preview, .. }) = &mut self.drag {
                    *preview = ms;
                }
            }
        }
        if finish {
            self.drag = None;
        }
        cx.notify()
    }

    pub fn strip(&self, overview: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let cue = self.current();
        let preview = self.nav.nf_preview.upgrade().and_then(|p| p.get());
        let (mut start, mut span) = self.view_range(cue.0, cue.1);
        let (active_index, a, b) = preview.unwrap_or((self.index, cue.0, cue.1));
        if preview.is_some() && (a < start || b > start + span) {
            span = span.max(b - a + 1000);
            start = ((a + b) / 2).saturating_sub(span / 2);
        }
        let mut active_times = (a, b);
        let editing = matches!(self.drag, Some(Drag::Edge {index,..}) if index==self.index);
        let highlight = preview.is_some()
            || editing
            || (self.timeline.cursor.is_none() && self.timeline.selection.is_none());
        if let Some(Drag::Edge { ms, end, index, .. }) = self.drag
            && index == self.index
        {
            if end {
                active_times.1 = ms
            } else {
                active_times.0 = ms
            }
        }
        let colors = self.prefs.wave.colors;
        let wave = self.prefs.wave;
        let preferred = usize::from(self.prefs.wave_vo2);
        let reference = [preferred, 1 - preferred]
            .into_iter()
            .filter_map(|i| self.references[i].as_ref())
            .find(|r| !r.rows.is_empty())
            .filter(|_| wave.reference);
        let dual = reference.is_some();
        let mut frames = Vec::new();
        if !overview {
            for (position, (i, c)) in Track(self.nav.search.delivery).rows(&self.rows).enumerate() {
                let active = highlight && i == active_index;
                let (a, b) = if active { active_times } else { (c.0, c.1) };
                if a < start + span && b > start {
                    let color = if !active && !self.prefs.alternating {
                        colors.inactive
                    } else if !self.prefs.alternating || position % 2 == 0 {
                        colors.first
                    } else {
                        colors.second
                    };
                    frames.push((a, b, active, color, false, c.2.clone()));
                }
            }
            frames.sort_by_key(|r| r.2);
        }
        let (base, length, lo, hi, data) = if overview {
            (
                0,
                self.timeline.duration(),
                start,
                start + span,
                self.timeline.summary.clone(),
            )
        } else {
            (
                start,
                span,
                if highlight { active_times.0 } else { 0 },
                if highlight { active_times.1 } else { 0 },
                self.timeline.samples.clone(),
            )
        };
        let gain = self.timeline.normalization
            * (if overview {
                1.
            } else {
                self.gain as f32 / 100.
            })
            / 32768.;
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let measure = bounds.clone();
        let selection = self.timeline.selection;
        let playhead = self.playhead;
        let footer = self.timeline.narrator_footer;
        let points = self.references.each_ref().map(|r| {
            r.iter().flat_map(|r| r.points.range(base+self.tc..base+self.tc+length))
                .map(|(&time,_)|time-self.tc).collect::<Vec<_>>()
        });
        let cursor = match self.drag {
            Some(Drag::Edge { ms, .. }) => ms,
            _ => self.timeline.cursor.unwrap_or(cue.0),
        };
        let voices = if overview || self.prefs.hide_speaker_bars {
            Vec::new()
        } else {
            self.voices.bars(base, length)
        };
        let self_duration = self.timeline.duration();
        let silent = wave.silent;
        let rate = self.streams.fps.map(|r| r.ratio());
        let timing = self.prefs.rules.timing(rate);
        let netflix = timing.is_some();
        let offsets = timing.map_or_else(
            || super::wave_mouse::offsets_ms(self.prefs.sc_offsets, self.prefs.sc_frames, rate),
            |nf| nf.zones(),
        );
        let gap = timing.map_or_else(
            || self.prefs.rules.gap_ms(rate), |nf| nf.gap_ms(),
        );
        let [before, after, _] = offsets;
        let left = base.saturating_sub(after);
        let cuts = if overview {
            vec![]
        } else {
            self.scenes.visible(left, base + length + before.max(gap) - left)
        };
        let zones = if wave.zones {
            super::wave_mouse::safety_zones(
                &cuts,
                frames.iter().map(|r| (r.0, r.1)),
                offsets,
                base,
                length,
            )
        } else {
            Vec::new()
        };
        // Only editable ranges participate in scene-change filtering.
        if !overview && let Some(reference) = reference {
            for c in &reference.rows {
                if let Some((a, b)) = crate::reference_delay::program_range(c, self.tc)
                    && a < start + span && b > start
                {
                    frames.push((a, b, false, colors.reference, true, c.2.clone()));
                }
            }
        }
        let area = canvas(
            move |rect, _, _| measure.set(rect),
            move |rect, _, w, cx| {
                let cols = f32::from(rect.size.width).round() as u64;
                let height = f32::from(rect.size.height);

                let full_height = height;
                let height = if overview {
                    (height - 10.).max(1.)
                } else {
                    height
                };
                for x in 0..cols {
                    let left = base + x * length / cols;
                    let right = base + ((x + 1) * length).div_ceil(cols);
                    let active = left < hi && right > lo;
                    let value = if overview {
                        peak(
                            &data,
                            x * data.len() as u64 * STEP / cols,
                            ((x + 1) * data.len() as u64 * STEP).div_ceil(cols),
                        )
                    } else {
                        peak(&data, left, right)
                    };
                    let column = |h: f32| {
                        Bounds::new(
                            rect.origin + point(px(x as f32), px((height - h) * 0.5)),
                            size(px(1.), px(h)),
                        )
                    };
                    let marker = overview && left <= lo && right > lo;
                    if silent && !overview && value.amplitude() < 328 && left < self_duration {
                        w.paint_quad(fill(column(height), rgb(0x252b34)));
                    }
                    if active || (wave.grid && !overview && left / 1000 != right / 1000) {
                        w.paint_quad(fill(
                            column(height),
                            if marker {
                                rgb(0xffffff)
                            } else if active {
                                rgb(colors.active)
                            } else {
                                rgb(0x27303b)
                            },
                        ));
                    }
                    let y = |v: i16| (height - 1.) * 0.5 * (1. - (v as f32 * gain).clamp(-1., 1.));
                    let top = y(value.max);
                    let bottom = y(value.min);
                    let wave = Bounds::new(
                        rect.origin + point(px(x as f32), px(top)),
                        size(px(1.), px(1. + bottom - top)),
                    );
                    w.paint_quad(fill(
                        wave,
                        if active || !overview {
                            rgb(colors.wave)
                        } else {
                            rgb(0x909aa6)
                        },
                    ));
                }
                let width = f32::from(rect.size.width);
                let block = |x: f32, y: f32, dx: f32, dy: f32| {
                    Bounds::new(rect.origin + point(px(x), px(y)), size(px(dx), px(dy)))
                };
                let scale = w.scale_factor();
                let pixel = 1. / scale;
                let align = |x: f32| {
                    ((x + f32::from(rect.origin.x)) * scale).floor() / scale
                        - f32::from(rect.origin.x)
                };
                let dashed = |w: &mut Window, x: f32, color: u32, from: f32, to: f32| {
                    let x = align(x).clamp(0., (width - pixel).max(0.));
                    for y in (0..((to - from) * scale) as usize).step_by(5) {
                        let top = from + y as f32 / scale;
                        w.paint_quad(fill(
                            block(x, top, pixel, (3. * pixel).min(to - top)),
                            rgb(color),
                        ));
                    }
                };
                if overview {
                    let (left, thumb) = slider(width, length, start, span);
                    w.paint_quad(fill(
                        block(0., full_height - 10., width, 10.),
                        rgb(0x252b34),
                    ));
                    w.paint_quad(fill(
                        block(left, full_height - 9., thumb, 8.),
                        rgb(0x909aa6),
                    ));
                } else {
                    let pos = |t: u64| width * (t as f64 - base as f64) as f32 / length as f32;
                    for &(a, b) in &zones {
                        w.paint_quad(fill(
                            block(pos(a), 0., pos(b) - pos(a), height),
                            rgba(if netflix { 0x9b8cff1c } else { 0x9b8cff52 }),
                        ));
                    }
                    if wave.zones && gap > 0 {
                        for &cut in &cuts {
                            let a = cut.saturating_sub(gap).max(base);
                            let b = cut.min(base + length);
                            if b > a {
                                let (top, band) = super::wave_mouse::gap_band(&zones, a, b, height, netflix);
                                w.paint_quad(fill(
                                    block(pos(a), top, pos(b) - pos(a), band),
                                    rgba(0xb5793288),
                                ));
                            }
                        }
                    }
                    let bottom = if voices.is_empty() {
                        height
                    } else {
                        (height - 7.).max(0.)
                    };
                    for (a, b, active, color, vo, text) in frames {
                        let top_lane = !dual || (vo != wave.swap);
                        let from = if top_lane { 0. } else { bottom / 2. };
                        let to = if dual && top_lane {
                            bottom / 2.
                        } else {
                            bottom
                        };
                        let (x, y) = (pos(a), pos(b));
                        let thick = if active { 2. } else { 1. };
                        let l = x.max(0.);
                        let r = y.min(width);
                        if r <= l || to - from < thick {
                            continue;
                        }
                        for v in [0., bottom - thick] {
                            if dual && (v == 0.) != top_lane {
                                continue;
                            }
                            w.paint_quad(fill(block(l, v, r - l, thick), rgb(color)));
                        }
                        for edge in [x, y] {
                            if edge >= 0. && edge <= width {
                                dashed(w, edge, color, from, to);
                            }
                        }
                        let available = r - l - 8.;
                        let font_px = wave.font_px as f32;
                        let line_height = font_px + 4.;
                        if wave.captions && available >= font_px && to - from >= line_height + 3. {
                            let mut label = (if wave.tags {
                                text
                            } else {
                                super::metrics::clean(&text, 0)
                            })
                            .lines()
                            .collect::<Vec<_>>()
                            .join(" / ");
                            let mut style = w.text_style();
                            style.font_weight = FontWeight::NORMAL;
                            style.color = rgb(color).into();
                            let shape = |text: &str| {
                                w.text_system().shape_line(
                                    text.to_owned().into(),
                                    px(font_px),
                                    &[style.to_run(text.len())],
                                    None,
                                )
                            };
                            let mut line = shape(&label);
                            if line.width() > px(available) {
                                let cut = line
                                    .index_for_x(px(available) - shape("…").width())
                                    .unwrap_or(0);
                                if cut == 0 {
                                    continue;
                                }
                                label.truncate(cut);
                                label.push('…');
                                line = shape(&label);
                            }
                            let y = if top_lane {
                                3.
                            } else {
                                bottom - line_height - 3.
                            };
                            w.paint_quad(fill(
                                block(
                                    l + 2.,
                                    y,
                                    f32::from(line.width()).min(available) + 4.,
                                    line_height,
                                ),
                                rgba(0x000000cc),
                            ));
                            let _ = line.paint(
                                rect.origin + point(px(l + 4.), px(y)),
                                px(line_height),
                                TextAlign::Left,
                                None,
                                w,
                                cx,
                            );
                        }
                    }
                    for (a, b, c) in voices {
                        w.paint_quad(fill(
                            block(pos(a), height - 6., (pos(b) - pos(a)).max(1.), 5.),
                            rgb(c),
                        ));
                    }
                    for time in cuts {
                        if (base..base + length).contains(&time) {
                            w.paint_quad(fill(
                                block(align(pos(time)), 0., pixel, height),
                                rgb(colors.scene),
                            ));
                        }
                    }
                }
                if !overview
                    && let Some((a, b)) = selection
                    && b > base
                    && a < base + length
                {
                    let x = width * a.saturating_sub(base) as f32 / length as f32;
                    let right = width * (b - base).min(length) as f32 / length as f32;
                    w.paint_quad(fill(block(x, 0., right - x, height), rgba(0x49afff50)));
                    for edge in [x, right - 1.] {
                        w.paint_quad(fill(block(edge, 0., 1., height), rgb(0x78cdff)));
                    }
                }
                for (i, track) in points.iter().enumerate() {
                    let color = rgb(if i == 0 { 0x54d6df } else { 0xffb651 });
                    for &t in track {
                        let x = align(width * (t - base) as f32 / length as f32);
                        let y = if i == 0 { 0. } else { (height - 10.).max(0.) };
                        w.paint_quad(fill(block(x, y, pixel, height.min(10.)), color));
                        w.paint_quad(fill(block(x, y, (width-x).clamp(0.,6.), height.min(3.)), color));
                    }
                }
                if let Some(t) = footer
                    && length > 0
                    && (base..=base + length).contains(&t)
                {
                    let x = align(width * (t - base) as f32 / length as f32)
                        .clamp(0., (width - pixel).max(0.));
                    let color = rgb(0xff70d0);
                    w.paint_quad(fill(block(x, 0., pixel, height), color));
                    let flag = width.min(9.);
                    w.paint_quad(fill(
                        block(x.min(width - flag), 0., flag, height.min(6.)),
                        color,
                    ));
                }
                if !overview && (base..base + length).contains(&cursor) {
                    dashed(
                        w,
                        width * (cursor - base) as f32 / length as f32,
                        colors.cursor,
                        0.,
                        height,
                    );
                }
                if let Some(t) = playhead
                    && t >= base
                    && t < base + length
                {
                    let x = width * (t - base) as f32 / length as f32;
                    w.paint_quad(fill(block(x - 1., 0., 3., height), rgba(0x000000aa)));
                    w.paint_quad(fill(block(x, 0., 1.5, height), rgb(0xffffff)));
                }
            },
        )
        .size_full();
        let hit = bounds.clone();
        let time = move |event: &MouseDownEvent| {
            let rect = bounds.get();
            let fraction = (f32::from(event.position.x - rect.origin.x)
                / f32::from(rect.size.width).max(1.))
            .clamp(0., 1.);
            base + (fraction as f64 * length as f64).round() as u64
        };
        let hover = hit.clone();
        let wheel = hit.clone();
        let middle = hit.clone();
        let menu_hit = hit.clone();
        let view = cx.weak_entity();
        let strip = div()
            .bg(rgb(colors.background))
            .id(if overview { "overview" } else { "waveform" })
            .test_support()
            .w_full()
            .when(overview, |d| d.h(px(28.)))
            .when(!overview, |d| d.flex_1().min_h_0())
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                if this.drag.is_some() || this.timeline.duration() == 0 {
                    return;
                }
                let (x, y) = match event.delta {
                    ScrollDelta::Lines(d) => (d.x, d.y),
                    ScrollDelta::Pixels(d) => (f32::from(d.x), f32::from(d.y)),
                };
                let delta = if y.abs() >= x.abs() { y } else { x };
                let delta = if this.prefs.wave.invert_wheel {
                    -delta
                } else {
                    delta
                };
                if delta == 0. {
                    return;
                }
                let zoom_modifier = if this.prefs.js.alt {
                    event.modifiers.alt
                } else {
                    event.modifiers.control
                };
                let modifier = if zoom_modifier {
                    1
                } else if event.modifiers.shift {
                    2
                } else {
                    0
                };
                let action = this.prefs.wheel[modifier];
                if action == 1 {
                    let rect = wheel.get();
                    let fraction = f32::from(event.position.x - rect.origin.x)
                        / f32::from(rect.size.width).max(1.);
                    let (left, next) = super::wave_mouse::zoom(
                        start,
                        span,
                        this.timeline.duration(),
                        fraction as f64,
                        delta > 0.,
                    );
                    this.timeline.zoom = Some(next);
                    this.timeline.offset = Some(left);
                } else if action == 2 {
                    this.gain = (this.gain + if delta > 0. { 5 } else { -5 }).clamp(25, 800);
                } else {
                    this.stop();
                    this.timeline.zoom = Some(span);
                    this.timeline.offset = Some(super::wave_mouse::pan(
                        start,
                        span,
                        this.timeline.duration(),
                        -0.25 * delta.signum() as f64,
                    ));
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .when(overview, |d| d.cursor_pointer())
            .when(!overview, |d| {
                d.cursor(
                    if self.hover_edge || matches!(self.drag, Some(Drag::Edge { .. })) {
                        CursorStyle::ResizeLeftRight
                    } else {
                        CursorStyle::Arrow
                    },
                )
                .on_mouse_move(cx.listener(
                    move |this, e: &MouseMoveEvent, _, cx| {
                        let rect = hover.get();
                        let x = f32::from(e.position.x - rect.origin.x);
                        let width = f32::from(rect.size.width);
                        let near = !this.nav.mode.locked()
                            && Track(this.nav.search.delivery)
                                .rows(&this.rows)
                                .any(|(_, c)| {
                                    [c.0, c.1].into_iter().any(|t| {
                                        t >= start
                                            && t <= start + span
                                            && (width * (t - start) as f32 / span as f32 - x).abs()
                                                <= 7.
                                    })
                                });
                        if this.hover_edge != near {
                            this.hover_edge = near;
                            cx.notify();
                        }
                    },
                ))
            })
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    if overview || this.drag.is_some() || this.timeline.duration() == 0 {
                        return;
                    }
                    this.stop();
                    this.timeline.zoom = Some(span);
                    this.drag = Some(Drag::Scroll {
                        pressed: event.position.x,
                        width: f32::from(middle.get().size.width).max(1.),
                        start,
                        span,
                    });
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let rect = hit.get();
                    let width = f32::from(rect.size.width).max(1.);
                    let x = f32::from(event.position.x - rect.origin.x);
                    this.timeline.selection = None;
                    this.nav.resume = None;
                    if overview {
                        this.stop();
                        this.video.edge = None;
                        this.timeline.cursor = None;
                        if event.position.y < rect.bottom() - px(10.) {
                            this.timeline.cursor = Some(time(event));
                            this.video.edge = this.timeline.cursor;
                            this.timeline.seek(time(event));
                            cx.notify();
                            return;
                        }
                        let pan_span = this.timeline.zoom.unwrap_or(12000);
                        let (left, thumb) = slider(width, length, start, pan_span);
                        let grab = if x >= left && x <= left + thumb {
                            x - left
                        } else {
                            thumb / 2.
                        };
                        this.drag = Some(Drag::Pan {
                            origin: rect.origin.x + px(grab),
                            travel: width - thumb,
                            limit: length.saturating_sub(pan_span),
                        });
                        this.move_wave(event.position.x, false, window, cx);
                    } else {
                        window.focus(&this.list_focus, cx);
                        this.stop();
                        let t = time(event);
                        if event.click_count == 2
                            && !event.modifiers.shift
                            && let Some(i) = Track(this.nav.search.delivery).hit(&this.rows, t)
                        {
                            this.run(super::Select(i), window, cx);
                            if this.index == i {
                                let row = &this.rows[i];
                                this.timeline.selection = Some((row.0, row.1));
                                this.timeline.cursor = Some(row.0);
                                this.video.edge = Some(row.0);
                                this.timeline.offset = Some(start);
                                this.timeline.zoom = Some(span);
                            }
                            cx.notify();
                            return;
                        }
                        let nearest = if this.nav.mode.locked() {
                            None
                        } else if event.modifiers.shift
                            && this
                                .rows
                                .get(this.index)
                                .is_some_and(|c| Track(this.nav.search.delivery).shows(c))
                        {
                            let c = this.current();
                            let end = t.abs_diff(c.1) < t.abs_diff(c.0);
                            Some((this.index, end, t))
                        } else {
                            Track(this.nav.search.delivery)
                                .rows(&this.rows)
                                .flat_map(|(i, c)| [(i, false, c.0), (i, true, c.1)])
                                .filter(|&(_, _, ms)| {
                                    ms >= start
                                        && ms <= start + span
                                        && ms.abs_diff(t) as f32 * width <= 7. * span as f32
                                })
                                .min_by_key(|&(i, _, ms)| (ms.abs_diff(t), i != this.index))
                        };
                        if let Some((index, end, ms)) = nearest {
                            this.drag = Some(Drag::Edge {
                                pressed: event.position.x,
                                origin: event.position.x
                                    - px((ms - start) as f32 * width / span as f32),
                                width,
                                start,
                                span,
                                end,
                                ms,
                                index,
                            });
                        }
                        if nearest.is_none() && this.timeline.duration() > 0 {
                            this.drag = Some(Drag::Select {
                                anchor: t.min(this.timeline.duration()),
                                pressed: event.position.x,
                                width,
                                start,
                                span,
                            });
                        }
                        this.timeline.cursor = Some(t);
                        this.video.edge = this.timeline.cursor;
                        if this.timeline.duration() > 0 {
                            this.timeline.offset = Some(start);
                            this.timeline.zoom = Some(span);
                        }
                        cx.notify();
                    }
                }),
            )
            .child(area);
        if overview {
            return strip.into_any_element();
        }
        strip
            .context_menu(move |m, w, cx| {
                let rect = menu_hit.get();
                let f = (f32::from(w.mouse_position().x - rect.origin.x)
                    / f32::from(rect.size.width).max(1.))
                .clamp(0., 1.);
                super::wave_menu::menu(
                    &view,
                    base + (f as f64 * length as f64).round() as u64,
                    m,
                    cx,
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod silent_navigation {
    use super::{Peak, STEP, Timeline};
    #[test]
    fn moves_between_zone_starts() {
        let sound = Peak {
            min: -700,
            max: 700,
        };
        let quiet = Peak::default();
        let t = Timeline {
            samples: vec![quiet, quiet, sound, quiet, quiet, sound].into(),
            ..Default::default()
        };
        assert_eq!(t.silence_start(0, true), Some(3 * STEP));
        assert_eq!(t.silence_start(3 * STEP, false), Some(0));
        assert_eq!(t.silence_start(3 * STEP, true), None);
        assert_eq!(t.silence_start(0, false), None);
    }
}
