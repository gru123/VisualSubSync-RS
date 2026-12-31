use super::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};

impl Editor {
    pub(super) fn filter_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use WaveFilter::*;
        let selected = self.filter;
        let view = cx.entity().downgrade();
        let name = match selected {
            Off => "none",
            BassCut => "90 Hz",
            Speech => "speech",
            Phone => "phone",
        };
        controls::dropdown(
            "wave-filter",
            format!("{}: {}", tr("filter"), tr(name)),
            selected != Off,
            cx,
        )
        .tooltip(tr(
            "enhance_speech_in_the_waveform_without_affecting_playback",
        ))
        .disabled(self.loading || self.dialog)
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
            for (f, label) in [
                (Off, "no_filter"),
                (BassCut, "bass_cut_from_90_hz"),
                (Speech, "speech_150_5000_hz"),
                (Phone, "phone_300_3400_hz"),
            ] {
                let view = view.clone();
                menu = menu.item(
                    PopupMenuItem::new(tr(label))
                        .checked(selected == f)
                        .on_click(move |_, w, cx| {
                            let _ = view.update(cx, |this, cx| this.run(FilterWave(f), w, cx));
                        }),
                );
            }
            menu
        })
    }

    pub(super) fn audio_menu(
        &self,
        key: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tracks = self.streams.audio.clone();
        let clean = self.separated.clone();
        let active = self.external_audio().is_some();
        let selected = if self.audio.is_some() {
            self.track
        } else {
            usize::MAX
        };
        let view = cx.entity().downgrade();
        let label = tracks
            .get(selected)
            .map(|t| {
                format!(
                    "Audio {}",
                    t.label.split(" · ").take(2).collect::<Vec<_>>().join(" · ")
                )
            })
            .unwrap_or_else(|| {
                if tracks.len() > 1 {
                    tr("select_audio").into()
                } else {
                    "Audio".into()
                }
            });
        let label = if active {
            "Audio • RoFormer".to_owned()
        } else {
            label
        };
        controls::dropdown(key, label, active, cx)
            .when(key == "voice-audio", |b| {
                b.border_1().border_color(cx.theme().border)
            })
            .tooltip(tr("audio_track_for_playback_waveform_and_diarization"))
            .disabled(self.loading || tracks.is_empty())
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                let mut menu = menu.scrollable(true).max_h(px(320.));
                for (i, t) in tracks.iter().enumerate() {
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(t.display_label(tr("audio.channels")))
                            .checked(!active && i == selected)
                            .on_click(move |_, w, cx| {
                                let _ = view.update(cx, |this, cx| this.run(Track(i), w, cx));
                            }),
                    );
                }
                if let Some((track, path)) = clean.clone() {
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("RoFormer • Audio {}", track + 1))
                            .checked(active)
                            .on_click(move |_, _, cx| {
                                let _ = view.update(cx, |this, cx| {
                                    this.analyze_source(
                                        track,
                                        Channels::All,
                                        this.filter,
                                        Some(path.clone()),
                                        cx,
                                    )
                                });
                            }),
                    );
                }
                menu
            })
    }
    pub(super) fn actor_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        controls::dropdown("actors", String::new(), false, cx)
            .accessibility_label(tr("select_actor"))
            .disabled(self.nav.mode.timing() || self.rows.is_empty())
            .tooltip(format!("{} · F9", tr("select_actor")))
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, cx| {
                Self::actor_choices(&view, menu, cx)
            })
    }
    pub(super) fn actor_choices(
        view: &WeakEntity<Editor>,
        menu: PopupMenu,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let Some(editor) = view.upgrade() else {
            return menu;
        };
        let editor = editor.read(cx);
        editor.prepare_actors();
        let mut names = editor.available_actors();
        names.insert(String::new());
        let targets = editor.selection.targets(editor.index);
        let mut actors = targets
            .iter()
            .filter_map(|&i| editor.rows.get(i))
            .map(|row| row.3.as_ref().map_or("", |event| event.actor.as_str()));
        let common = actors
            .next()
            .filter(|first| actors.all(|actor| actor == *first));
        let mut menu = menu.scrollable(true).max_h(px(300.));
        for name in names {
            let view = view.clone();
            let label = if name.is_empty() {
                tr("no_actor").into()
            } else {
                editor.actor_slots.borrow().label(&name)
            };
            menu = menu.item(
                PopupMenuItem::new(label)
                    .checked(common == Some(name.as_str()))
                    .on_click(move |_, w, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.actor
                                .update(cx, |f, cx| f.set_value(name.clone(), w, cx));
                            this.edit_actor(name.clone(), true, cx);
                        });
                    }),
            );
        }
        menu
    }
}

impl Editor {
    pub(super) fn scene_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use scenes::Method::*;
        let view = cx.entity().downgrade();
        let action = self.scenes.label();
        let busy = self.jobs[progress::SCENES].is_some();
        let has_cuts = self.scenes.has_results();
        controls::dropdown("scene-method", tr("scenes").into(), false, cx)
            .disabled(!self.streams.video)
            .tooltip(tr("detect_and_display_scene_changes"))
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
                if busy || has_cuts {
                    let v = view.clone();
                    menu = menu.item(PopupMenuItem::new(tr(action)).on_click(move |_, w, cx| {
                        let _ = v.update(cx, |this, cx| this.run(Scenes, w, cx));
                    }));
                    if busy {
                        return menu;
                    }
                    menu = menu.separator();
                }
                for (m, label) in [
                    (Cpu, tr("detect_scenes_cpu")),
                    (Vulkan, tr("detect_scenes_vulkan")),
                ] {
                    let view = view.clone();
                    menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.recalculate(m, cx);
                            cx.notify();
                        });
                    }));
                }
                let view = view.clone();
                menu.item(
                    PopupMenuItem::new(tr("last_analysis_diagnostics")).on_click(
                        move |_, w, cx| {
                            let _ = view.update(cx, |this, cx| {
                                let report = if this.scenes.report.is_empty() {
                                    tr("no_measurements_run_scene_detection").to_owned()
                                } else {
                                    this.scenes.report.clone()
                                };
                                w.open_alert_dialog(cx, move |a, _, cx| {
                                    let a = a.centered();
                                    a.title(commands::centered(tr("scene_diagnostics")))
                                        .description(commands::centered(report.clone()))
                                        .footer(commands::footer("OK", None, cx))
                                });
                            });
                        },
                    ),
                )
            })
    }
}
