use super::*;
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};

macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!("../assets/toolbar/", $name, ".svg")) as &[u8]
    };
}

// Stable ids are also the keys saved in preferences. Each row is a tool group.
const GROUPS: &[&[(&str, &[u8], &str)]] = &[
    &[
        ("prev", icon!("previous"), "previous_subtitle"),
        ("play", icon!("pause-resume"), "play_pause"),
        ("end", icon!("play-to-end"), "play_to_end"),
        ("stop", icon!("stop"), "stop"),
        ("loop", icon!("loop"), "loop"),
        ("next", icon!("next"), "next_subtitle"),
    ],
    &[
        ("zoom_in", icon!("zoom-in"), "zoom_in"),
        ("zoom_out", icon!("zoom-out"), "zoom_out"),
        ("zoom_cue", icon!("zoom-selection"), "zoom_selection"),
        ("zoom_reset", icon!("zoom-all"), "zoom_all"),
        ("vertical", icon!("zoom-vertical"), "zoom_vertical"),
        (
            "gain_down",
            icon!("amplitude-decrease"),
            "decrease_waveform_amplitude",
        ),
        (
            "gain_up",
            icon!("amplitude-increase"),
            "increase_waveform_amplitude",
        ),
    ],
    &[
        ("earlier", icon!("shift-back-5"), "shift_by_5_frames"),
        ("later", icon!("shift-forward-5"), "shift_by_5_frames_2"),
        ("follow", icon!("follow-subtitle"), "follow_subtitle"),
        ("timing", icon!("mode-normal"), "normal_timing_edit"),
    ],
    &[
        ("speaker_bars", icon!("speaker-bars"), "show_speaker_bars"),
        ("video", icon!("toggle-video"), "toggle_video"),
        ("cinema", icon!("fullscreen"), "full_screen"),
        ("js_check", icon!("error-report"), "error_report"),
        ("preferences", icon!("preferences"), "preferences"),
    ],
];

mod catalog;
pub(crate) use catalog::restore as restore_order;
use catalog::{AUDIO, CHANNELS, CLOCK, FILTER, SHOTS, TOOLS, badge};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct DragIcon(&'static str);

impl Render for DragIcon {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .cursor(CursorStyle::ClosedHand)
            .rounded_md()
            .p_2()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(tr(self.0))
    }
}

fn tool_icon(id: &'static str, color: Hsla, suffix: &'static str) -> Div {
    let item = div()
        .text_color(color)
        .flex()
        .gap_1()
        .items_center()
        .justify_center();
    if id == CLOCK {
        return item.child("00:00");
    }
    // GPUI skips inline SVGs without an explicit color on the SVG itself.
    item.child(
        gpui_kit::svg()
            .data(TOOLS[id].symbol)
            .size(px(19.))
            .flex_none()
            .text_color(color),
    )
    .when(!suffix.is_empty(), |d| d.child(suffix))
}

impl Editor {
    pub fn toolbar_settings(&self, w: &mut Window, cx: &mut Context<Self>) {
        let editor = cx.weak_entity();
        let order = Rc::new(RefCell::new(
            catalog::visible(
                self.prefs.toolbar_order.as_deref(),
                &self.prefs.toolbar_hidden,
            )
            .collect::<Vec<_>>(),
        ));
        let group = Rc::new(Cell::new(None::<usize>));
        let search =
            cx.new(|cx| InputState::new(w, cx).placeholder(tr("search_commands_or_shortcuts")));
        w.subscribe(
            &search,
            cx,
            |_, _: &gpui_kit::component::input::InputEvent, w, _| w.refresh(),
        )
        .detach();
        let size = commands::DialogSize::new("toolbar-size.txt", [920., 560.], [400., 320.], 162., cx);
        let scroll: [ScrollHandle; 3] = Default::default();
        w.open_dialog(cx, move |d, w, cx| {
            let [width, height] = size.dimensions(w);
            let selected = order.borrow();
            let query = search.read(cx).value().trim().to_lowercase();
            let mut preview = div()
                .id("toolbar-preview").track_scroll(&scroll[0])
                .overflow_y_scroll()
                .max_h(px((height * 0.32).max(94.)))
                .flex_none()
                .flex()
                .flex_col()
                .gap_1();
            let (top, bottom) = catalog::bars(&selected);
            for (upper, title, items, offset) in [
                (true, "toolbar.upper", top, 0),
                (false, "toolbar.lower", bottom, top.len()),
            ] {
                let draft = order.clone();
                let mut line = div()
                    .id(title)
                    .flex_none()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_1()
                    .p_1()
                    .rounded_md()
                    .bg(controls::overlay(cx, 0.06))
                    .drag_over::<DragIcon>(|s, _, _, cx| s.bg(cx.theme().primary.opacity(0.12)))
                    .on_drop(move |drag: &DragIcon, w, _| {
                        catalog::append_to(&mut draft.borrow_mut(), drag.0, upper);
                        w.refresh();
                    })
                    .child(div().text_xs().px_1().line_height(px(34.)).child(tr(title)));
                for (i, &id) in items.iter().enumerate() {
                    let draft = order.clone();
                    let label = match id {
                        AUDIO => "select_audio",
                        CHANNELS => "show_all_audio_channels",
                        FILTER => "filter",
                        SHOTS => "scenes",
                        CLOCK => "time",
                        _ => TOOLS[id].label,
                    };
                    line = line.child(
                        div()
                            .id(("toolbar-slot", offset + i))
                            .flex_none()
                            .rounded_md()
                            .cursor(CursorStyle::OpenHand)
                            .px_2()
                            .h(px(34.))
                            .flex()
                            .items_center()
                            .text_xs()
                            .bg(cx.theme().background)
                            .hover(|s| s.bg(cx.theme().secondary))
                            .tooltip(move |w, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(tr(label)).build(w, cx)
                            })
                            .child(match id {
                                AUDIO | FILTER | SHOTS => div().child(format!("{} ▾", tr(label))),
                                CHANNELS => div().child(format!("{} / {}", tr("all"), tr("center"))),
                                _ => tool_icon(id, cx.theme().foreground, badge(id)),
                            })
                            .on_drag(DragIcon(id), move |_, _, _, cx| cx.new(|_| DragIcon(label)))
                            .drag_over::<DragIcon>(|s, _, _, cx| s.bg(cx.theme().primary.opacity(0.25)))
                            .on_drop(move |drag: &DragIcon, w, cx| {
                                cx.stop_propagation();
                                catalog::reorder(&mut draft.borrow_mut(), drag.0, id);
                                w.refresh();
                            }),
                    );
                }
                preview = preview.child(line);
            }
            let mut filters = bar().flex_wrap().gap_1();
            for (i, title) in std::iter::once("all").chain(keys::GROUP_NAMES).enumerate() {
                let filter = i.checked_sub(1);
                let current = group.clone();
                filters = filters.child(
                    ui_button(("toolbar-group", i), cx)
                        .indicate(group.get() == filter, cx)
                        .label(tr(title))
                        .on_click(move |_, w, _| {
                            current.set(filter);
                            w.refresh();
                        }),
                );
            }
            let mut grid = div()
                .id(("toolbar-catalog", group.get().map_or(0, |g| g + 1)))
                .track_scroll(&scroll[2]).h_full()
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2();
            let mut found = false;
            let tile_width = catalog::tile_width(width - 16.);
            let Some(view) = editor.upgrade() else {
                return d;
            };
            let state = view.read(cx);
            for (g, title) in keys::GROUP_NAMES.into_iter().enumerate() {
                if group.get().is_some_and(|filter| filter != g) {
                    continue;
                }
                let mut tiles = div().flex().flex_none().flex_wrap().gap(px(6.));
                let mut count = 0;
                for (idx, &(id, _, _)) in keys::ACTIONS.iter().enumerate() {
                    let tool = TOOLS[id];
                    if tool.group != g {
                        continue;
                    }
                    let name = tr(tool.label);
                    let shortcut = keys::display_binding(state.hint(id));
                    if !query.is_empty()
                        && !format!("{name} {id} {shortcut}")
                            .to_lowercase()
                            .contains(&query)
                    {
                        continue;
                    }
                    count += 1;
                    let draft = order.clone();
                    let active = selected.contains(&id);
                    let colors = controls::palette(active, cx);
                    let hover_border = if active {
                        colors.fg.opacity(0.6)
                    } else {
                        controls::overlay(cx, 0.16)
                    };
                    tiles =
                        tiles.child(
                            div()
                                .id(("tool-choice", idx))
                                .relative()
                                .w(px(tile_width))
                                .h(px(110.))
                                .flex_none()
                                .rounded(px(6.))
                                .border_1()
                                .bg(if active {
                                    colors.bg
                                } else {
                                    controls::overlay(cx, 0.04)
                                })
                                .border_color(if active {
                                    colors.fg.opacity(0.40)
                                } else {
                                    controls::overlay(cx, 0.08)
                                })
                                .text_color(colors.fg)
                                .hover(move |d| d.bg(colors.hover).border_color(hover_border))
                                .active(move |d| d.bg(colors.pressed))
                                .cursor_pointer()
                                .flex()
                                .flex_col()
                                .items_center()
                                .text_center()
                                .p_1()
                                .text_xs()
                                .line_height(px(15.))
                                .child(
                                    div().h(px(22.)).flex_none().flex().items_center().child(
                                        tool_icon(tool.id, colors.fg, catalog::tile_badge(id)),
                                    ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .w_full()
                                        .min_h_0()
                                        .flex()
                                        .items_center()
                                        .child(
                                            div()
                                                .w_full()
                                                .whitespace_normal()
                                                .line_clamp(4)
                                                .child(name),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .flex_none()
                                        .h(px(16.))
                                        .truncate()
                                        .child(shortcut),
                                )
                                .when(active, |d| {
                                    d.child(div().absolute().top_1().right_1().text_sm().child("✓"))
                                })
                                .tooltip(move |w, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(name).build(w, cx)
                                })
                                .on_click(move |_, w, _| {
                                    catalog::toggle(&mut draft.borrow_mut(), id);
                                    w.refresh();
                                }),
                        );
                }
                if count > 0 {
                    found = true;
                    grid = grid
                        .child(
                            div()
                                .flex_none()
                                .text_sm()
                                .child(format!("{} · {count}", tr(title))),
                        )
                        .child(tiles);
                }
            }
            if !found {
                grid = grid.child(tr("no_results"));
            }
            let reset = order.clone();
            let saved = order.clone();
            let target = editor.clone();
            let body = div()
                .flex()
                .flex_col()
                .gap_2()
                .h(px(height))
                .w_full()
                .child(
                    bar()
                        .flex_wrap()
                        .child(div().flex_1().min_w(px(160.)).child(Input::new(&search)))
                        .child(
                            ui_button("toolbar-defaults", cx)
                                .label(tr("restore_defaults"))
                                .on_click(move |_, w, _| {
                                    *reset.borrow_mut() = catalog::DEFAULT.to_vec();
                                    w.refresh();
                                }),
                        ),
                )
                .child(
                    bar()
                        .flex_wrap()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("toolbar.preview")),
                        )
                        .child(div().text_xs().child(tr("toolbar.reorder"))),
                )
                .child(controls::scroll_column(preview, &scroll[0]).flex_none())
                .child(
                    div()
                        .w_full()
                        .h(px(1.))
                        .flex_none()
                        .bg(controls::overlay(cx, 0.16)),
                )
                .child(controls::scroll_column(
                    div()
                        .id("toolbar-filters").track_scroll(&scroll[1])
                        .flex_none()
                        .max_h(px((height * 0.21).max(34.)))
                        .overflow_y_scroll()
                        .child(filters), &scroll[1],
                ).flex_none())
                .child(controls::scroll_column(grid, &scroll[2]).min_h_0().flex_1());
            d.centered()
                .w(px(width))
                .surface_overlay(size.handles(), size.offset())
                .title(commands::centered(tr("toolbar")))
                .close_button(true)
                .child(body)
                .footer(commands::preferences_footer("OK", cx))
                .on_ok(move |_, _, cx| {
                    let _ = target.update(cx, |this, cx| {
                        let ids = saved.borrow();
                        if !ids.contains(&"timing")
                            && this.prefs.toolbar_order.as_ref().map_or_else(
                                || !this.prefs.toolbar_hidden.contains("timing"),
                                |old| old.contains(&"timing"),
                            )
                        {
                            this.nav.mode = Default::default();
                        }
                        this.prefs.toolbar_hidden = GROUPS
                            .iter()
                            .flat_map(|group| group.iter())
                            .filter(|t| !ids.contains(&t.0))
                            .map(|t| t.0.to_owned())
                            .collect();
                        this.prefs.toolbar_order =
                            (ids.as_slice() != catalog::DEFAULT).then(|| ids.clone());
                        this.persist_settings(cx);
                    });
                    true
                })
        });
        cx.notify();
    }
    pub(super) fn vertical_zoom(&self, w: &mut Window, cx: &mut Context<Self>) {
        let slider = cx.new(|_| {
            SliderState::new()
                .min(25.)
                .max(800.)
                .step(5.)
                .default_value(self.gain as f32)
        });
        cx.subscribe(&slider, |this, _, ev: &SliderEvent, cx| {
            if let SliderEvent::Change(value) = ev {
                this.gain = value.start().round() as i32;
                cx.notify();
            }
        })
        .detach();
        let top = (w.mouse_position().y - px(68.))
            .clamp(px(12.), (w.viewport_size().height - px(138.)).max(px(12.)));
        w.open_dialog(cx, move |d, _, cx| {
            d.margin_top(top)
                .title(commands::centered(format!(
                    "{} · {:.0}%",
                    tr("zoom_vertical"),
                    slider.read(cx).value().start()
                )))
                .child(Slider::new(&slider))
        });
        cx.notify();
    }
    pub fn transport(&self, upper: bool, span: u64, w: &Window, cx: &mut Context<Self>) -> Div {
        let playing = self.nav.range.is_some() && (self.video.playing || self.playhead.is_some());
        let mut row = bar().gap(px(2.)).when(!upper, |r| {
            r.min_w(relative(1.)).px_1().h(px(38.))
        });
        let mut previous = None;
        let cue = self.current();
        let saved = self.prefs.toolbar_order.as_deref();
        let (top, bottom) = catalog::bars(saved.unwrap_or(catalog::DEFAULT));
        for &id in if upper { top } else { bottom } {
            if saved.is_none() && id != CLOCK && self.prefs.toolbar_hidden.contains(id) {
                continue;
            }
            match id {
                AUDIO => {
                    row = row.child(self.audio_menu("tracks", cx));
                    continue;
                }
                CHANNELS => {
                    row = row.child(
                        bar()
                            .gap(px(2.))
                            .rounded(px(7.))
                            .bg(controls::overlay(cx, 0.06))
                            .child(
                                self.button("all", Channel(Channels::All), cx)
                                    .tooltip(tr("show_all_audio_channels")),
                            )
                            .child(
                                self.button("center", Channel(Channels::Center), cx)
                                    .tooltip(tr(self.center_unavailable().unwrap_or(
                                        "show_the_center_channel_fc_usually_dialogue",
                                    ))),
                            ),
                    );
                    continue;
                }
                FILTER => {
                    row = row.child(self.filter_menu(cx));
                    continue;
                }
                SHOTS => {
                    row = row.child(self.scene_menu(cx));
                    continue;
                }
                _ => {}
            }
            if id == CLOCK {
                row =
                    row.child(
                        div()
                            .px_2()
                            .flex_none()
                            .font_family("Consolas")
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(21.))
                            .line_height(px(26.))
                            .text_color(rgb(match self.prefs.theme_name.as_str() {
                                "Pride and Prejudice" => 0x28594a,
                                "Sense and Sensibility" => 0x96c5ad,
                                _ if self.prefs.light => 0x005b49,
                                _ => 0x47e7ac,
                            }))
                            .child(self.display_time(
                                self.playhead.or(self.timeline.cursor).unwrap_or(cue.0),
                            )),
                    );
                previous = None;
                continue;
            }
            if !self.streams.video && matches!(id, "video" | "cinema") {
                continue;
            }
            let tool = TOOLS[id];
            let (symbol, label) = (tool.symbol, tool.label);
            let section = if self.prefs.toolbar_order.is_none() {
                GROUPS.iter().position(|g| g.iter().any(|t| t.0 == id))
            } else {
                None
            };
            if previous.is_some() && previous != section {
                row = row.child(
                    div()
                        .flex_none()
                        .mx(px(4.))
                        .h(px(18.))
                        .w(px(1.))
                        .bg(controls::overlay(cx, 0.10)),
                );
            }
            previous = section;
            if id == "fn_view" {
                let owner = cx.weak_entity();
                let mode = self.nav.search.delivery;
                let current = tr(delivery::view_title(mode));
                let hint = format!("{} · {current}", tr("fn.view"));
                row = row.child(
                    ui_button(id, cx)
                        .flex_none()
                        .indicate(mode.is_some(), cx)
                        .accessibility_label(hint.clone())
                        .tooltip(hint)
                        .label(format!("FN · {current} ▾"))
                        .dropdown_menu(move |m, _, cx| delivery::view_menu(&owner, m, cx)),
                );
                continue;
            }
            let (blocked, checked) = self.menu_flags(id);
            let active = match id {
                "loop" => self.nav.repeat,
                "speaker_bars" => !self.prefs.hide_speaker_bars,
                "timing" => self.nav.mode != list_edit::WorkMode::Normal,
                "video" => !self.video.hidden,
                "wave_text" => self.prefs.wave.captions,
                "toggle_overlap" => self.prefs.wave.prevent_overlap,
                "spell_toggle" => self.prefs.spell,
                _ => checked,
            };
            let action = if id == "play" && (playing || self.nav.resume.is_some()) {
                "pause"
            } else {
                id
            };
            let label = match (id, action) {
                ("play", "pause") if playing => "pause",
                ("play", "pause") => "pause_resume",
                ("play", _) => "play",
                _ => label,
            };
            let (image, mode_name) = match (id, self.nav.mode) {
                ("play", _) if playing => (icon!("pause"), ""),
                ("play", _) => (icon!("play"), ""),
                ("timing", list_edit::WorkMode::Edit) => (icon!("mode-edit"), "Edit"),
                ("timing", list_edit::WorkMode::Timing) => (icon!("mode-timing"), "Timing"),
                ("timing", _) => (symbol, "Normal"),
                _ => (symbol, ""),
            };
            let disabled = blocked
                || match id {
                    "play_prev" => self.index == 0,
                    "play_next" => self.index + 1 >= self.rows.len(),
                    "play_current" | "remove" | "apply" | "merge" | "merge_prev" | "merge_next" => {
                        self.rows.is_empty()
                    }
                    "scan_cuts" | "frame_cursor" | "frame_start" | "frame_stop" => {
                        !self.streams.video
                    }
                    "pause" => self.nav.range.is_none() && self.nav.resume.is_none(),
                    "edge_start" | "edge_stop" | "edge_next" => {
                        self.timeline.cursor.is_none()
                            || self.rows.is_empty()
                            || self.nav.mode.locked()
                    }
                    "earlier" | "later" => {
                        self.nav.mode.locked() || self.rows.is_empty() || self.streams.fps.is_none()
                    }
                    "prev" => self.index == 0,
                    "next" => self.index + 1 >= self.rows.len(),
                    "play" | "end" | "loop" => {
                        self.audio.is_none()
                            && !(self.streams.video
                                && self.streams.audio.is_empty()
                                && !self.video.hidden)
                    }
                    "gain_down" => self.gain <= 25,
                    "gain_up" => self.gain >= 800,
                    _ => false,
                };
            let key = match id {
                "gain_down" => "−",
                "gain_up" => "+",
                "earlier" => "−5fs",
                "later" => "+5fs",
                "follow" => "follow_subtitle",
                _ => id,
            };
            let primary = id == "play";
            let colors = controls::palette(active, cx);
            let color = if primary && !disabled {
                rgb(0x15191f).into()
            } else {
                colors.fg
            };
            let button = ui_button(key, cx)
                .flex_none()
                .when(primary, |b| {
                    controls::play(b, cx).when(!disabled, |b| b.bg(rgb(controls::PLAY_BACKGROUND)))
                })
                .when(!primary, |b| b.indicate(active, cx))
                .w(px(match id {
                    "timing" => 88.,
                    "vertical" => 78.,
                    "play" => 34.,
                    _ if !badge(id).is_empty() => 76.,
                    _ => 30.,
                }))
                .p_0()
                .accessibility_label(tr(label))
                .child(
                    div()
                        .group(id)
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .child(
                            gpui_kit::svg()
                                .data(image)
                                .size(px(18.))
                                .flex_none()
                                .text_color(if disabled { color.opacity(0.35) } else { color })
                                .when(!disabled && !primary, |svg| {
                                    svg.group_hover(id, |style| style.text_color(colors.hover_fg))
                                }),
                        )
                        .when(!badge(id).is_empty(), |d| {
                            d.child(div().text_xs().child(badge(id)))
                        })
                        .when(id == "vertical", |d| d.child(format!("{}%", self.gain)))
                        .when(id == "timing", |d| d.child(mode_name)),
                )
                .disabled(disabled)
                .tooltip(if id == "timing" && self.nav.mode.locked() {
                    tr("edit_text_only_times_locked").to_string()
                } else {
                    format!(
                        "{}  {}",
                        tr(label),
                        keys::display_binding(self.hint(action))
                    )
                })
                .on_click(cx.listener(move |this, _, w, cx| match id {
                    "js_check" => this.check_plugins(w, cx),
                    "preferences" => this.preferences_panel(w, cx),
                    "vertical" => this.vertical_zoom(w, cx),
                    "timing" => {
                        w.focus(&this.list_focus, cx);
                        this.nav.mode = this.nav.mode.next();
                        this.drag = None;
                        this.hover_edge = false;
                        cx.notify();
                    }
                    _ => this.command(action, w, cx),
                }));
            row = row.child(button);
        }
        row.when(!upper && w.viewport_size().width > px(1180.), |d| {
            d.child(
                div()
                    .flex_1()
                    .text_right()
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} {:.3} s  /  {} {:.3} s",
                        tr("subtitle_3"),
                        (cue.1 - cue.0) as f64 / 1000.,
                        tr("view"),
                        span as f64 / 1000.
                    )),
            )
        })
    }
}
