use super::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};

use std::sync::Arc;

pub fn logo() -> Arc<RenderImage> {
    // Use a single frame here because the ICO decoder picks the largest frame.
    decode_icon(include_bytes!("../resources/title-16.ico"))
}

pub fn about_icon() -> Arc<RenderImage> {
    decode_icon(include_bytes!("../resources/vss.ico"))
}

fn decode_icon(bytes: &[u8]) -> Arc<RenderImage> {
    let mut pixels = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico)
        .expect("embedded VSS icon")
        .into_rgba8();
    for p in pixels.pixels_mut() {
        p.0.swap(0, 2)
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}

impl Editor {
    pub fn modal(&self) -> bool {
        self.project_setup
            || self.speech.open
            || self.dialogue.is_some()
            || (self.voices.open && self.prefs.panel)
    }
    pub fn dismiss(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog || self.speech.busy() || self.prefs.installing {
            return;
        }
        if self.project_setup {
            self.project_setup = false;
            self.message.clear();
            w.focus(&self.list_focus, cx);
            cx.notify();
            return;
        }

        if self.speech.open {
            self.close_speech(w, cx);
            return;
        }
        if self.dialogue.take().is_some() {
            self.message.clear()
        } else {
            self.clear_token(w, cx);
            self.prefs.panel = false;
            self.prefs.help_seen = true;
            self.persist_settings(cx);
        }
        w.focus(&self.list_focus, cx);
        cx.notify()
    }
    fn project_panel(&self, cx: &mut Context<Self>) -> Div {
        let mut files = div().flex().flex_col().p_4().gap_2();
        for (label, action, path) in [
            ("open_movie_or_audio", Audio, self.media.as_ref()),
            ("open_subtitle", Open, self.prefs.source.as_ref()),
            (
                "open_reference_vo",
                ReferenceFile(0),
                self.references[0].as_ref().map(|r| &r.path),
            ),
            (
                "open_reference_vo_2",
                ReferenceFile(1),
                self.references[1].as_ref().map(|r| &r.path),
            ),
        ] {
            let name = path
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "—".into());
            files = files.child(
                bar()
                    .child(self.button(label, action, cx).w(px(208.)))
                    .when(!matches!(action, Audio), |row| {
                        let owner = cx.weak_entity();
                        row.child(ui_button(format!("encoding-{label}"), cx)
                            .compact()
                            .label(tr("open.encoding"))
                            .disabled(self.dialog)
                            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |mut menu, _, _| {
                                use encoding_rs::*;
                                for enc in [WINDOWS_1250, ISO_8859_2, WINDOWS_1252, WINDOWS_1251,
                                    WINDOWS_1253, WINDOWS_1254, WINDOWS_1255, WINDOWS_1256,
                                    WINDOWS_1257, WINDOWS_1258, KOI8_R, KOI8_U, SHIFT_JIS,
                                    ISO_2022_JP, EUC_KR, GBK, BIG5, UTF_16LE, UTF_16BE] {
                                    let owner = owner.clone();
                                    menu = menu.item(PopupMenuItem::new(enc.name()).on_click(move |_, w, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            if !this.dialog {
                                                this.pick_input(action, Some(enc), w, cx);
                                            }
                                        });
                                    }));
                                }
                                menu.scrollable(true).max_h(px(320.))
                            }))
                    })
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .when_some(match action {
                        ReferenceFile(slot) if path.is_some() => Some(slot),
                        _ => None,
                    }, |row, slot| row.child(
                        ui_button(("clear-reference", slot), cx)
                            .compact()
                            .label(tr("clear"))
                            .disabled(self.dialog || self.save_pending)
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.run(RemoveReference(slot), w, cx);
                            })),
                    )),
            );
        }
        files.track_focus(&self.cinema_focus)
            .child(tr("set_the_timecode_before_loading_subtitles_changing_it"))
            .child(bar().child(tr("program_tc")).child(div().w(px(160.)).child(Input::new(&self.tc_field).id("program-tc").aria_label(tr("program_start_timecode")))).child(self.button("set_tc",SetTimecode,cx)))
            .child(bar().justify_center().child(self.button("save_subtitles",Save,cx))
                .child(ui_button("write-project", cx).indicate(true, cx).label(tr("save_project")).disabled(self.prefs.source.is_none()||self.dialog).on_click(cx.listener(|this,_,w,cx|{
                    match this.set_tc(w,cx){Ok(())=>this.pick_config("write",w,cx),Err(e)=>{this.message=e;cx.notify();}}
                }))))
            .child(div().text_color(cx.theme().warning).child(self.message.clone()))
    }
    pub fn layer(&self, editor: Div, w: &Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.modal() {
            return editor.into_any_element();
        }
        let (title, height, body) = if self.project_setup {
            (
                tr("project_properties"),
                410.,
                self.project_panel(cx).into_any_element(),
            )
        } else if self.speech.open {
            let (height, body) = self.speech_panel(cx);
            (
                if self.speech.isolate_only {
                    "isolate_vocals_slow_3"
                } else {
                    "speech_to_text"
                },
                height,
                body,
            )
        } else if self.dialogue.is_some() {
            (
                "narrator_dialogue_list",
                540.,
                self.dialogue_panel(cx).into_any_element(),
            )
        } else {
            (
                "speaker_diarization_setup_and_help",
                490.,
                div()
                    .track_focus(&self.cinema_focus)
                    .id("setup-body")
                    .size_full()
                    .overflow_y_scroll()
                    .p_3()
                    .child(self.setup_panel(cx))
                    .into_any_element(),
            )
        };
        let size = w.viewport_size();
        let width = px(680.).min(size.width * 0.94);
        let height = px(height)
            .min(size.height * 0.88)
            .min(size.height * (0.5 * f32::from(size.width) / f32::from(width).max(1.)));
        let card = div()
            .id("tool-dialog")
            .test_support()
            .w(width)
            .h(height)
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tokens.background)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                bar()
                    .px_3()
                    .py_1()
                    .child(div().w(px(32.)))
                    .child(
                        div()
                            .flex_1()
                            .text_center()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(title)),
                    )
                    .child(
                        ui_button("dismiss-tool", cx)
                            .w(px(32.))
                            .p_0()
                            .label("×")
                            .tooltip(tr("close"))
                            .disabled(self.dialog || self.speech.busy() || self.prefs.installing)
                            .on_click(cx.listener(|this, _, w, cx| this.dismiss(w, cx))),
                    ),
            )
            .child(div().flex_1().min_h_0().child(body));
        div()
            .relative()
            .size_full()
            .text_sm()
            .text_color(cx.theme().foreground)
            .child(editor)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(rgba(0x000000a0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                        if e.keystroke.key == "escape" {
                            this.dismiss(w, cx);
                            cx.stop_propagation()
                        }
                    }))
                    .child(card),
            )
            .into_any_element()
    }
    pub fn navigation(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        use gpui_kit::base::actions::{SelectLeft, SelectRight};
        let title = self
            .nav
            .project
            .as_deref()
            .and_then(|path| path.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| {
                if self.loaded || self.dirty {
                    &self.name
                } else {
                    self.media
                        .as_deref()
                        .and_then(|path| path.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("VisualSubSync RS")
                }
            })
            .to_owned();
        let caption = if self.dirty {
            format!("{title} •")
        } else {
            title.clone()
        };
        if self.caption != caption {
            w.set_window_title(&caption);
            self.caption = caption;
        }

        // Match the explicit font size and horizontal padding in header().
        let style = w.text_style();
        let measure = |text: &str| {
            f32::from(
                w.text_system()
                    .shape_line(
                        text.to_owned().into(),
                        px(14.),
                        &[style.to_run(text.len())],
                        None,
                    )
                    .width(),
            )
        };
        let widths = navigation::HEADERS.map(|name| measure(tr(name)).ceil() + 10.);
        let width = f32::from(w.viewport_size().width);
        let mac = cfg!(target_os = "macos");
        let menu_width = 28. + widths.iter().sum::<f32>();
        let compact = navigation::compact(width, menu_width, measure(&title));
        let show = !mac && (!compact || self.nav.menu.is_some());
        let margin = if mac {
            88.
        } else if compact {
            112.
        } else {
            menu_width + 10.
        };
        // The draggable title bar owns only the area after the menu. The
        // passive caption is centered against the whole window, not this area.
        bar()
            .relative()
            .w_full()
            .gap_0()
            .bg(cx.theme().title_bar)
            .on_action(cx.listener(|this, _: &SelectLeft, w, cx| this.step_menu(-1, w, cx)))
            .on_action(cx.listener(|this, _: &SelectRight, w, cx| this.step_menu(1, w, cx)))
            .when(!mac, |d| {
                d.child(
                    div()
                        .id("vss-menu")
                        .test_support()
                        .size(px(28.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            img(self.logo.clone())
                                .size(px(16.))
                                .object_fit(ObjectFit::Contain),
                        ),
                )
            })
            .when(!mac && compact, |d| {
                d.child(
                    ui_button("compact-menu", cx)
                        .label("☰")
                        .accessibility_label("Menu")
                        .tooltip("Menu  ·  Alt / F10")
                        .on_click(cx.listener(|this, _, w, cx| this.toggle_menu(w, cx))),
                )
            })
            .when(show, |d| {
                d.children(
                    navigation::HEADERS
                        .iter()
                        .enumerate()
                        .map(|(i, &label)| self.header(i, label, widths[i], cx)),
                )
            })
            .child(
                div().flex_1().min_w_0().child(
                    gpui_kit::component::TitleBar::new()
                        .when(!mac, |bar| bar.pl_0())
                        .bg(cx.theme().title_bar),
                ),
            )
            .when(!compact || !show, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(margin))
                        .right(px(margin))
                        .top_0()
                        .bottom_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(14.))
                        .child(div().min_w_0().truncate().child(title))
                        .when(self.dirty, |d| d.child(div().flex_none().ml_1().child("•"))),
                )
            })
    }
}
