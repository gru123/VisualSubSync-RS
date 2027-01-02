use super::*;
use gpui_kit::component::{
    checkbox::Checkbox,
    menu::{DropdownMenu, PopupMenuItem},
    radio::Radio,
    tab::{Tab, TabBar},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const TABS: [&str; 9] = [
    "general",
    "subtitle",
    "error_checking",
    "hotkeys",
    "mouse",
    "fonts",
    "timing_mode",
    "wav_display",
    "js_plugins",
];
fn tab_rows(widths: &[f32], available: f32) -> Vec<std::ops::Range<usize>> {
    let mut rows = Vec::new();
    let mut start = 0;
    let mut used = 0.;
    for (i, &width) in widths.iter().enumerate() {
        if i > start && used + width > available {
            rows.push(start..i);
            start = i;
            used = 0.;
        }
        used += width;
    }
    if start < widths.len() {
        rows.push(start..widths.len());
    }
    rows
}

#[cfg(test)]
mod tab_tests {
    use super::tab_rows;

    #[test]
    fn preferences_tab_rows() {
        let widths = [120., 150., 110., 130.];
        assert_eq!(tab_rows(&widths, 510.), vec![0..4]);
        assert_eq!(tab_rows(&widths, 270.), vec![0..2, 2..4]);
        assert_eq!(tab_rows(&widths, 90.), vec![0..1, 1..2, 2..3, 3..4]);
    }
}

const OPTIONS: [&str; 27] = [
    "create_bak_on_save",
    "autosave_before_playback",
    "load_most_recent_project_on_startup",
    "square_brackets",
    "parentheses",
    "braces",
    "spell_checking",
    "extra_symspell_suggestions",
    "check_text_in",
    "alternate_red_and_blue",
    "show_speaker_bars",
    "show_vo_2_on_waveform",
    "place_the_subtitle_list_below_the_editor",
    "show_subtitle_text_on_waveform",
    "show_vo_track_on_waveform",
    "swap_subtitle_and_vo_lanes",
    "show_formatting_tags",
    "snap_subtitle_edges_to_visible_scene_changes_6",
    "keep_the_minimum_gap_when_dragging_subtitle_edges",
    "reverse_mouse_wheel_direction_on_waveform",
    "show_character_counts_beside_each_editor_line",
    "show_one_second_grid",
    "show_safety_zones_around_scene_changes",
    "show_silent_zones",
    "nf.timing",
    "nf.children",
    "nf.sdh",
];
impl Editor {
    pub fn preferences_panel(&self, w: &mut Window, cx: &mut Context<Self>) {
        self.preferences_at(0, w, cx)
    }
    pub fn preferences_at(&self, initial: usize, w: &mut Window, cx: &mut Context<Self>) {
        let p = &self.prefs;
        let hotkeys = keys::Draft::new(&p.shortcuts, &p.shortcut_presets, w, cx);
        let wave_colors = Rc::new(Cell::new(p.wave.colors));
        let checks = Rc::new(Cell::new([
            p.backup,
            p.on_play,
            p.reopen,
            p.ignore & 1 != 0,
            p.ignore & 2 != 0,
            p.ignore & 4 != 0,
            p.spell,
            p.symspell,
            p.check_square,
            p.alternating,
            !p.hide_speaker_bars,
            p.wave_vo2,
            preferences::ORDERS[p.order].iter().find(|&&id| id != 0) == Some(&2),
            p.wave.captions,
            p.wave.reference,
            p.wave.swap,
            p.wave.tags,
            p.wave.snap_scene,
            p.wave.prevent_overlap,
            p.wave.invert_wheel,
            p.line_counts,
            p.wave.grid,
            p.wave.zones,
            p.wave.silent,
            p.rules.netflix,
            p.rules.nf_children,
            p.rules.nf_sdh,
        ]));

        let js = plugin_settings::Draft::new(self, w, cx);
        let active_js = js.active.clone();
        let profile_name = Rc::new(Cell::new("Baguette"));
        let plugin_search = js.search_input(w, cx);
        let tab = Rc::new(Cell::new(initial));
        let mode = Rc::new(Cell::new(self.nav.mode));
        let timing_space = Rc::new(Cell::new(p.timing_space));
        let wheel = Rc::new(Cell::new(p.wheel));
        let fonts = Rc::new(RefCell::new(p.fonts.clone()));
        let rate = self.streams.fps.map(|r| r.ratio());
        let fallback = p.sc_offsets;
        let units = Rc::new(Cell::new(p.sc_frames.map(|n| n.is_some())));
        let offset = |i: usize| p.sc_frames[i].unwrap_or(fallback[i]).to_string();
        let fields = [
            p.minutes.to_string(),
            p.sizes[0].to_string(),
            p.sizes[1].to_string(),
            p.markers.clone(),
            p.rules.text.clone(),
            p.rules.duration.to_string(),
            p.rules.min_ms.to_string(),
            p.rules.max_ms.to_string(),
            p.rules.max_cps.to_string(),
            p.rules.max_line.to_string(),
            p.rules.min_gap.to_string(),
            p.rules.max_wpm.to_string(),
            p.wave.font_px.to_string(),
            offset(0), offset(1), offset(2),
        ]
        .map(|v| cx.new(|cx| InputState::new(w, cx).default_value(v)));
        let folder = p
            .last
            .as_ref()
            .or(p.source.as_ref())
            .and_then(|p| p.parent())
            .map(PathBuf::from)
            .unwrap_or_else(|| speakers::home().join("Recovery"));
        let error = Rc::new(Cell::new(false));
        let view = cx.entity();
        let dimensions =
            commands::DialogSize::new("preferences-size.txt", [890., 410.], [855., 370.], 180., cx);
        let language = if p.rules.nf_language.is_empty() { p.dictionary.code } else { &p.rules.nf_language };
        let nf_code = Rc::new(Cell::new(crate::nf::guides::find(language).map_or("und", |g| g.code)));
        let nf = crate::nf::Timing::new(rate);
        w.open_dialog(cx, move |d, w, cx| {
            let labels = TABS.map(tr);
            let rem = f32::from(w.rem_size());
            let widths = labels.map(|label| {
                commands::label_width(w, label, 0.875) + 1.5 * rem + 4.
            });
            // Dialog padding and the two ends of the folder strip.
            let inset = 3.5 * rem;
            let dimensions = dimensions.fit_width(widths.iter().sum::<f32>() + inset);
            let [width, height] = dimensions.dimensions(w);
            let rows = tab_rows(&widths, width - inset);
            let height = (height - rows.len().saturating_sub(1) as f32 * 2.5 * rem).max(100.);
            let index = tab.get();
            let mut tabs = div().flex().flex_col().flex_none().w_full();
            for range in rows {
                let start = range.start;
                let target = tab.clone();
                let mut strip = TabBar::new(("preferences-tabs", start)).folder();
                if range.contains(&index) {
                    strip = strip.selected_index(index - start);
                }
                tabs = tabs.child(strip
                    .children(range.map(|i| Tab::new().aria_label(labels[i]).child(labels[i])))
                    .on_click(move |i, w, _| {
                        target.set(start + *i);
                        w.refresh()
                    }));
            }
            let check = |i: usize| {
                let flags = checks.clone();
                Checkbox::new(("pref-option", i))
                    .label(tr(OPTIONS[i]))
                    .checked(flags.get()[i])
                    .on_change(move |value, w, _| {
                        let mut next = flags.get();
                        next[i] = *value;
                        flags.set(next);
                        w.refresh();
                    })
            };
            let guide = crate::nf::guides::find(nf_code.get());
            let limits = guide.map(|g| g.limits(checks.get()[25], checks.get()[26]));
            let setting = |i: usize, title: &'static str| {
                bar().flex_wrap().child(cell(tr(title), 285.))
                    .child(div().w(px(if i == 4 { 355. } else { 100. })).child(match (checks.get()[24], i) {
                        (true, 6) => div().child(format!("{} (NF)", nf.minimum_ms(nf_code.get()=="ja"))).into_any_element(),
                        (true, 7) => div().child(format!("{} (NF)",crate::nf::guides::MAX_MS)).into_any_element(),
                        (true, 8 | 9) if limits.is_some() => {
                            let l = limits.unwrap();
                            div().child(format!("{} (NF)", if i == 8 {l.cps} else {l.line})).into_any_element()
                        }
                        (true, 10) => div().child(format!("{} (NF)", nf.gap_ms())).into_any_element(),
                        _ => Input::new(&fields[i]).into_any_element(),
                    }))
            };
            let mut body = div()
                .flex()
                .flex_col()
                .p_3()
                .gap_3()
                .id("preferences-body").when(index!=8&&index!=3,|d|d.overflow_y_scroll()).when(index==8||index==3,|d|d.overflow_hidden()).h(px(height))
                .border_1()
                .border_color(cx.theme().border);
            match index {
                0 => {
                    let folder = folder.clone();
                    let editor = view.downgrade();
                    body = body
                        .child(tr("autosave_and_backups"))
                        .child(check(0))
                        .child(check(1))
                        .child(
                            bar().flex_wrap()
                                .child(tr("autosave_every"))
                                .child(div().w(px(75.)).child(Input::new(&fields[0])))
                                .child(tr("min_0_disables"))
                                .child(
                                    ui_button("backup-dir", cx)
                                        .label(tr("show_backup_folder"))
                                        .on_click(move |_, _, cx| {
                                            let editor = editor.clone();
                                            commands::open_folder(folder.clone(), cx, move |message, cx| {
                                                let _ = editor.update(cx, |this, cx| {
                                                    this.message = message;
                                                    cx.notify();
                                                });
                                            });
                                        }),
                                ),
                        )
                        .child(check(2))
                        .child(check(12))
                        .child({
                            let target=view.downgrade();
                            ui_button("voice-test-settings",cx).label(tr("voice_classification_test"))
                                .disabled(view.read(cx).menu_flags("voice_test").0)
                                .tooltip(tr("requires_audio_and_subtitles"))
                                .on_click(move |_,w,cx|{let _=target.update(cx,|this,cx|this.voice_test(w,cx));})
                        })
                        .child(bar()
                            .child(ui_button("model-folder",cx).primary().label(tr("models_and_add_ons_folder"))
                                .on_click(|_,w,cx|model_store::settings(w,cx)))
                            .child(div().flex_1().min_w_0().truncate().child(model_store::configured().display().to_string())));
                }
                1 => {
                    let target = js.options.borrow().rs_choice();
                    let options = js.options.clone();
                    let speed = controls::dropdown("rs-target", plugin_settings::rs_label(target), false, cx)
                        .dropdown_menu(move |mut menu, _, _| {
                            for n in [0, 2, 3, 4, 1] {
                                let options = options.clone();
                                menu = menu.item(PopupMenuItem::new(plugin_settings::rs_label(n))
                                    .checked(target == n).on_click(move |_, w, _| {
                                        options.borrow_mut().set_rs(n);
                                        w.refresh();
                                    }));
                            }
                            menu
                        });
                    let draft = js.clone();
                    let inputs = fields.clone();
                    let modes = units.clone();
                    let selected = profile_name.clone();
                    let profiles = controls::dropdown("baguette", selected.get().to_owned(), false, cx)
                        .dropdown_menu(move |mut menu, _, _| {
                            for (name, profile) in plugin_settings::profiles() {
                                let draft = draft.clone();
                                let inputs = inputs.clone();
                                let modes = modes.clone();
                                let selected = selected.clone();
                                menu = menu.item(PopupMenuItem::new(name.replace('_', " "))
                                    .on_click(move |_, w, cx| {
                                        draft.apply_profile(profile);
                                        selected.set(name.as_str());
                                        modes.set([false; 3]);
                                        for (i, value) in [6, 7, 8, 10, 13, 14, 15].into_iter()
                                            .zip(profile.timing.into_iter().chain(profile.offsets)) {
                                            inputs[i].update(cx, |field, cx| field.set_value(value.to_string(), w, cx));
                                        }
                                        w.refresh();
                                    }));
                            }
                            menu.scrollable(true).max_h(px(380.))
                        });
                    let unit_width = (commands::label_width(w, tr("frames"), 0.875) + 32.).max(76.);
                    let mut zones = div().flex().flex_col().gap_1().min_w_0()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD)
                            .child(tr("scene_change_safety_zone_offsets")));
                    for (i, label) in ["start_before_scene_change", "stop_after_scene_change",
                        "filter_inside_subtitle"].into_iter().enumerate() {
                        let input = &fields[13 + i];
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
                        zones = zones.child(bar().w_full()
                            .child(div().flex_1().min_w_0().child(tr(label)))
                            .child(div().w(px(100.)).child(Input::new(input).aria_label(tr(label))))
                            .child(button));
                    }
                    let stacked = width / rem < 48.;
                    let stats = div().flex().flex_col().gap_2().min_w_0()
                        .when(!stacked, |d| d.flex_1())
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD)
                            .child(tr("ignore_in_statistics")))
                        .children((3..6).map(check));
                    body = body
                        .child(bar().child(check(24)).child(ui_button("nf-guide", cx).label("Netflix ↗")
                            .on_click(|_, _, cx| cx.open_url("https://partnerhelp.netflixstudios.com/hc/en-us/articles/360051554394-Timed-Text-Style-Guide-Subtitle-Timing-Guidelines"))))
                        .when(checks.get()[24], |d| {
                            let code = nf_code.clone();
                            let name = guide.map_or(tr("general"), |g| g.name);
                            let url = format!("https://partnerhelp.netflixstudios.com/hc/en-us/articles/{}", guide.map_or(215758617, |g| g.article));
                            let selector = controls::dropdown("nf-language", name.into(), false, cx)
                                .w(px(235.)).dropdown_menu(move |mut menu, _, _| {
                                    for (key, label) in std::iter::once(("und", tr("general"))).chain(
                                        crate::nf::guides::GUIDES.iter().map(|g| (g.code,g.name))
                                    ) {
                                        let code = code.clone();
                                        menu = menu.item(PopupMenuItem::new(label).on_click(move |_,w,_| {
                                            code.set(key);
                                            w.refresh();
                                        }));
                                    }
                                    menu.scrollable(true).max_h(px(320.))
                                });
                            d.child(bar().flex_wrap().child(tr("language")).child(selector)
                                .when(guide.is_some(), |row| row.child(check(25)).child(check(26)))
                                .child(ui_button("nf-article",cx).label("↗").tooltip(name)
                                    .on_click(move |_,_,cx| cx.open_url(&url))))
                                .when_some(limits, |d,l| d.child(div().text_sm().child(format!(
                                    "{} CPS  ·  {} {}  ·  {}–{} ms", l.cps, tr("maximum_characters_per_line"), l.line,
                                    nf.minimum_ms(nf_code.get()=="ja"), l.max))))
                                .child(div().text_sm().child(tr("nf.hint")))
                        })
                        .child(bar().flex_wrap()
                            .child(div().w(px(285.)).child(tr("reading_speed_target_when_extending_subtitles")))
                            .child(speed)
                            .when(!checks.get()[24], |row| row.child(tr("preset")).child(profiles)))
                        .child(setting(4, "default_text_for_new_subtitles"))
                        .child(setting(5, "new_subtitle_duration_ms"))
                        .child(setting(10, "minimum_gap_ms"))
                        .child(div().flex().flex_none().w_full().gap_4()
                            .when(stacked, |d| d.flex_col())
                            .child(zones.when(!stacked, |d| d.w(px(401. + unit_width)))
                                .child(div().text_xs().child(tr("click_a_unit_to_change_it_set_filter"))))
                            .child(stats))
                        .child(tr("dialogue_markers_no_spaces"))
                        .child(Input::new(&fields[3]))
                }
                2 => {
                    body = body
                        .child(tr("red_warnings_in_the_list_0_disables_a"))
                        .child(setting(6, "minimum_duration_ms"))
                        .child(setting(7, "maximum_duration_ms"))
                        .child(setting(8, "maximum_cps"))
                        .child(setting(11, "maximum_wpm"))
                        .child(setting(9, "maximum_characters_per_line"))
                        .children((6..9).map(check))
                        .child(js.sorting(cx));
                }
3=>body=body.child(hotkeys.panel(cx)),
                4 => {
                    body = body.child(tr("mouse_wheel"));
                    for (action, name) in [
                        "time_scrolling",
                        "horizontal_zoom",
                        "zoom_vertical",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let mut row = bar().flex_wrap().child(cell(tr(name), 235.));
                        for (m, label) in [tr("no_modifier"), if js.options.borrow().alt {"Alt"}else{"Ctrl"}, "Shift"]
                            .into_iter()
                            .enumerate()
                        {
                            let wheel = wheel.clone();
                            row = row.child(
                                div().w(px((commands::label_width(w, label, 0.875) + 32.).max(145.))).child(
                                    Radio::new(("wheel", action * 3 + m))
                                        .checked(wheel.get()[m] == action)
                                        .label(label)
                                        .on_click(move |_, w, _| {
                                            let mut map = wheel.get();
                                            if let Some(old) = map.iter().position(|&a| a == action)
                                            {
                                                map.swap(m, old);
                                                wheel.set(map);
                                                w.refresh();
                                            }
                                        }),
                                ),
                            );
                        }
                        body = body.child(row);
                    }
                    body=body.children((17..20).map(check));
                }
                5 => {
                    for (i, label) in ["editor_font", "subtitle_list_font"]
                        .iter()
                        .enumerate()
                    {
                        let font = fonts.borrow()[i].clone();
                        let names = fonts.clone();
                        body = body.child(
                            bar()
                                .child(cell(tr(label), 205.))
                                .child(
                                    controls::dropdown(("prefs-font", i), font, false, cx)
                                        .w(px(300.))
                                        .dropdown_menu(move |mut menu, w, _| {
                                            for name in w.text_system().all_font_names() {
                                                let names = names.clone();
                                                menu = menu.item(
                                                    PopupMenuItem::new(name.clone()).on_click(
                                                        move |_, w, _| {
                                                            names.borrow_mut()[i] = name.clone();
                                                            w.refresh()
                                                        },
                                                    ),
                                                );
                                            }
                                            menu.scrollable(true).max_h(px(320.))
                                        }),
                                )
                                .child(div().w(px(80.)).child(Input::new(&fields[i + 1])))
                                .child("px"),
                        );
                    }
                    body=body.child(check(20)).child(setting(12,"waveform_text_size_px"));
                }
                6 => {
                    use list_edit::WorkMode::*;
                    for (i, (value, label)) in
                        [(Normal, "Normal"), (Timing, "Timing"), (Edit, "Edit")]
                            .into_iter()
                            .enumerate()
                    {
                        let selected = mode.clone();
                        body = body.child(
                            Radio::new(("pref-mode", i))
                                .label(label)
                                .checked(selected.get() == value)
                                .on_click(move |_, w, _| {
                                    selected.set(value);
                                    w.refresh()
                                }),
                        );
                    }
                    body = body.child(tr("space_during_playback_in_timing_mode"));
                    for (i, label) in [
                        "off",
                        "create_a_new_subtitle",
                        "retime_the_current_subtitle_and_advance_to_the",
                    ].into_iter().enumerate() {
                        let choice = timing_space.clone();
                        body = body.child(
                            Radio::new(("timing-space", i))
                                .label(tr(label))
                                .checked(choice.get() == i as u8)
                                .on_click(move |_, w, _| {
                                    choice.set(i as u8);
                                    w.refresh()
                                }),
                        );
                    }
                    body = body.child(div().text_xs().child(tr(
                        "click_the_list_hold_space_for_the_duration",
                    )));
                }
                8 => body=body.child(js.render(view.downgrade(),&plugin_search,checks.get()[24].then_some(&plugin_rules::NETFLIX),cx)),
                _ => {
                    body = body
                        .child(wave_palette(wave_colors.clone(),cx))
                        .child(wave_options(check, width / rem));
                }
            }
            if error.get() {
                body = body.child(tr(
                    "check_duration_1_60000_ms_limits_0_60000",
                ));
            }
            let wave_colors=wave_colors.clone();
            let js=js.clone();
            let active_js=active_js.clone();
            let fields = fields.clone();
            let units = units.clone();
            let flags = checks.clone();
            let nf_code = nf_code.clone();
            let view = view.clone();
            let fonts = fonts.clone();
            let timing_space = timing_space.clone();
            let mode = mode.clone();
            let wheel = wheel.clone();
            let error = error.clone();
            let hotkeys=hotkeys.clone();
 d.keyboard(!hotkeys.listening()).centered()
                .w(px(width))
                .surface_overlay(dimensions.handles(), dimensions.offset())
                .title(commands::centered(tr("preferences")))
                .child(tabs)
                .child(body)
                .footer({
                    let draft = js.clone();
                    let wheel = wheel.clone();
                    let presets = ui_button("js-presets", cx)
                        .border_1().border_color(controls::overlay(cx,0.25))
                        .tooltip("Spirit / VSS 2 / Enhanced")
                        .label(draft.preset_label(wheel.get()))
                        .on_click(move |_, w, cx| draft.presets(wheel.clone(), w, cx));
                    let ok = "OK";
                    bar().w_full().flex_wrap()
                        .child(presets)
                        .child(div().flex_1())
                        .child(div().flex_none().child(commands::preferences_footer(ok,cx)))
                })
                .on_ok(move |_, w, cx| {
                    if !js.ready(flags.get()[24].then_some(&plugin_rules::NETFLIX),w,cx) { return false; }
                    let numbers =
                        [0, 1, 2].map(|i| fields[i].read(cx).value().trim().parse::<u32>().ok());
                    let markers = fields[3].read(cx).value().to_string();
                    let [
                        Some(minutes @ 0..=120),
                        Some(a @ 10..=32),
                        Some(b @ 10..=32),
                    ] = numbers
                    else {
                        error.set(true);
                        w.refresh();
                        return false;
                    };
                    let number = |i: usize| fields[i].read(cx).value().trim().parse::<u64>().unwrap_or(u64::MAX);
                    let rules = preferences::SubtitleRules {
                        text: fields[4].read(cx).value().to_string(),
                        duration: number(5),
                        min_ms: number(6),
                        max_ms: number(7),
                        max_cps: number(8),
                        max_line: number(9),
                        min_gap: number(10),
                        netflix: flags.get()[24],
                        nf_language: nf_code.get().to_owned(),
                        nf_children: flags.get()[25],
                        nf_sdh: flags.get()[26],
                        max_wpm: number(11),
                    };
                    let font_px = number(12);
                    let offsets = [13, 14, 15].map(number);
                    if offsets.iter().any(|&n| n > 60000) || !(10..=32).contains(&font_px) || !rules.valid() || markers.contains(char::is_whitespace) {
                        error.set(true);
                        w.refresh();
                        return false;
                    }
                    view.update(cx, |this, cx| {
                        let f = flags.get();
                        let p = &mut this.prefs;
                        let dictionary = js.dictionary.get().unwrap_or(p.dictionary);
                        let reload = dictionary.code != p.dictionary.code || [p.spell, p.symspell, p.check_square] != [f[6], f[7], f[8]];
                        p.dictionary = dictionary;
                        let frames = units.get();
                        p.sc_frames = [0, 1, 2].map(|i| frames[i].then_some(offsets[i]));
                        let ms = [0, 1, 2].map(|i| if frames[i] { fallback[i] } else { offsets[i] });
                        p.sc_offsets = wave_mouse::offsets_ms(ms, p.sc_frames, rate);
                        p.minutes = minutes as u64;
                        p.sizes = [a, b];
                        p.line_counts = f[20];
                        let updated=js.options.borrow().clone();
                        if js.applied.get() || p.js.hide_scenes!=updated.hide_scenes {this.scenes.hidden=updated.hide_scenes;}
                        p.js=updated;
                        p.plugins=active_js.borrow().clone();
                        p.fonts = fonts.borrow().clone();
                        p.markers = markers;
                        p.rules = rules;
                        p.backup = f[0];
                        p.on_play = f[1];
                        p.reopen = f[2];
                        p.ignore = f[3] as u8 + 2 * f[4] as u8 + 4 * f[5] as u8;
                        p.spell = f[6];
                        p.symspell = f[7];
                        p.check_square = f[8];
                        p.alternating = f[9];
                        p.hide_speaker_bars = !f[10];
                        p.wave_vo2 = f[11];
                        p.wave = preferences::WaveOptions {
                            colors:wave_colors.get(),captions:f[13], reference:f[14], swap:f[15], tags:f[16],
                            snap_scene:f[17], prevent_overlap:f[18], invert_wheel:f[19],
                            grid:f[21], zones:f[22], silent:f[23],
                            font_px:font_px as u32,
                        };
                        p.wheel = wheel.get();
                        p.timing_space = timing_space.get();
                        this.timing_hold = None;
                        let order = preferences::ORDERS[p.order];
                        if (order.iter().find(|&&id| id != 0) == Some(&2)) != f[12] {
                            let swapped = order.map(|id| if id == 0 { 0 } else { 3 - id });
                            if let Some(i) = preferences::ORDERS.iter().position(|o| *o == swapped)
                            {
                                p.order = i;
                            }
                        }
                        this.nav.mode = mode.get();
                        this.drag = None;
                        this.hover_edge = false;
this.prefs.shortcuts=hotkeys.map.borrow().clone();
this.prefs.shortcut_presets=hotkeys.saved.borrow().clone();
this.schedule(cx);
                        this.persist_settings(cx);
                        if reload {
                            this.load_spelling(cx);
                        }
                    });
                    true
                })
        });
    }
}

// Keep the indices of the existing preference flags when grouping the controls.
const WAVE_SUBTITLES: [usize; 6] = [13, 14, 15, 11, 16, 9];
const WAVE_MARKERS: [usize; 4] = [10, 21, 22, 23];

fn wave_options(check: impl Fn(usize) -> Checkbox, width_rem: f32) -> Div {
    let stacked = width_rem < 43.;
    let column = |title: &'static str| {
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .when(!stacked, |d| d.flex_1())
            .gap_3()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(tr(title)))
    };
    let subtitles = column("wave.subtitles").children(WAVE_SUBTITLES.map(&check));
    let [speakers, grid, zones, silence] = WAVE_MARKERS.map(check);
    let markers = column("wave.markers")
        .child(speakers)
        .child(grid)
        .child(zones)
        .child(silence);
    div()
        .flex()
        .flex_none()
        .w_full()
        .gap_4()
        .when(stacked, |d| d.flex_col())
        .child(subtitles)
        .child(markers)
}

fn wave_palette(draft: Rc<Cell<preferences::WaveColors>>, cx: &App) -> Div {
    let hover = controls::overlay(cx, 0.12);
    let reset = draft.clone();
    let mut panel = div()
        .flex()
        .flex_col()
        .flex_none()
        .gap_0()
        .pb_2()
        .border_b_1()
        .border_color(controls::overlay(cx, 0.2))
        .child(
            bar()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("waveform_colors")),
                )
                .child(div().flex_1())
                .child(
                    ui_button("reset-wav", cx)
                        .label(tr("restore_defaults"))
                        .on_click(move |_, w, _| {
                            reset.set(Default::default());
                            w.refresh()
                        }),
                ),
        );
    type Field = fn(&mut preferences::WaveColors) -> &mut u32;
    let fields: [(&str, Field); 9] = [
        ("wave", |p| &mut p.wave),
        ("background", |p| &mut p.background),
        ("cursor", |p| &mut p.cursor),
        ("scene_change", |p| &mut p.scene),
        ("subtitle_1", |p| &mut p.first),
        ("subtitle_2", |p| &mut p.second),
        ("original_vo", |p| &mut p.reference),
        ("active_subtitle_background", |p| &mut p.active),
        ("inactive_subtitle", |p| &mut p.inactive),
    ];
    for (row, group) in fields.chunks(3).enumerate() {
        let mut line = bar().w_full();
        for (i, &(label, field)) in group.iter().enumerate() {
            let color = *field(&mut draft.get());
            let state = draft.clone();
            let title = tr(label);
            line = line.child(
                div()
                    .id(("wav-color", 3 * row + i))
                    .text_sm()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .rounded_md()
                    .p_1()
                    .hover(move |d| d.bg(hover))
                    .child(
                        div()
                            .size(px(16.))
                            .flex_none()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgba(0xffffff33))
                            .bg(rgb(color)),
                    )
                    .child(div().flex_1().min_w_0().whitespace_normal().child(title))
                    .on_click(move |_, w, cx| {
                        let state = state.clone();
                        plugin_settings::pick_rgb(title.into(), color, w, cx, move |c| {
                            let mut p = state.get();
                            *field(&mut p) = c;
                            state.set(p);
                        });
                    }),
            );
        }
        panel = panel.child(line);
    }
    panel
}

#[cfg(test)]
mod wave_tests {
    use super::{OPTIONS, WAVE_MARKERS, WAVE_SUBTITLES};

    #[test]
    fn waveform_groups_preserve_flags() {
        let mut flags = [WAVE_SUBTITLES.as_slice(), WAVE_MARKERS.as_slice()].concat();
        flags.sort_unstable();
        assert_eq!(flags, [9, 10, 11, 13, 14, 15, 16, 21, 22, 23]);
        assert_eq!(OPTIONS[WAVE_MARKERS[2]], "show_safety_zones_around_scene_changes");
    }
}
