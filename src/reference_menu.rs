use super::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use reference_delay::Change;

impl Editor {
    pub(super) fn reference_controls(&self, slot: usize, cx: &mut Context<Self>) -> Div {
        let reference = self.references[slot].as_ref().unwrap();
        let ms = reference.delay.ms;
        let active = ms != 0;
        let title = format!("{} #{}", tr("original_vo"), slot + 1);
        let owner = cx.weak_entity();
        let reset = owner.clone();
        let count = reference.points.len();
        let undo = reference.delay.target(Change::Undo);
        let redo = reference.delay.target(Change::Redo);
        let label = if active {
            format!("⚠ {ms:+} ms · {title}")
        } else {
            format!("{title} · 0 ms")
        };
        let button = controls::field_dropdown(("reference-delay", slot), label, active, cx)
            .disabled(reference.rows.is_empty())
            .tooltip(format!("{} · {}", tr("delay"), reference.path.display()))
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |mut menu, w, cx| {
                let view = owner.clone();
                menu = menu
                    .submenu(
                        format!("◆ {} · {count}", tr("sync.points")),
                        w,
                        cx,
                        move |sub, w, cx| Self::sync_menu(&view, slot, sub, w, cx),
                    )
                    .separator();
                let item = |label: String, change: Change| {
                    let owner = owner.clone();
                    PopupMenuItem::new(label).on_click(move |_, w, cx| {
                        let _ =
                            owner.update(cx, |this, cx| this.request_delay(slot, change, w, cx));
                    })
                };
                let custom = owner.clone();
                menu = menu
                    .scrollable(true)
                    .max_h(px(420.))
                    .item(PopupMenuItem::new(format!("{}…", tr("custom"))).on_click(
                        move |_, w, cx| {
                            let _ = custom.update(cx, |this, cx| this.custom_delay(slot, w, cx));
                        },
                    ))
                    .separator();
                for step in [1000, 500, 100, 10, 1] {
                    for delta in [-step, step] {
                        menu = menu.item(item(
                            format!("{delta:+} ms   →   {:+} ms", ms + delta),
                            Change::Set(ms + delta),
                        ));
                    }
                }
                menu = menu.separator();
                for (key, change, target) in
                    [("undo", Change::Undo, undo), ("redo", Change::Redo, redo)]
                {
                    let label = target.map_or_else(
                        || tr(key).to_string(),
                        |t| format!("{} · {t:+} ms", tr(key)),
                    );
                    menu = menu.item(item(label, change).disabled(target.is_none()));
                }
                menu.item(item("0 ms".into(), Change::Set(0)).disabled(!active))
            });
        bar()
            .w_full()
            .gap_1()
            .when(active, |d| {
                d.rounded_md().border_1().border_color(rgb(0xe59c28))
            })
            .child(div().min_w_0().flex_1().child(button))
            .child(self.memory_button(slot, cx))
            .when(active, |d| {
                d.child(
                    ui_button(("reset-reference", slot), cx)
                        .label("↺ 0 ms")
                        .tooltip(tr("restore_defaults"))
                        .on_click(move |_, w, cx| {
                            let _ = reset.update(cx, |this, cx| {
                                this.request_delay(slot, Change::Set(0), w, cx)
                            });
                        }),
                )
            })
    }

    fn custom_delay(&self, slot: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(reference) = &self.references[slot] else {
            return;
        };
        let path = reference.path.clone();
        let ms = reference.delay.ms;
        let field = cx.new(|cx| InputState::new(w, cx).default_value(ms.to_string()));
        let owner = cx.weak_entity();
        let invalid = std::rc::Rc::new(std::cell::Cell::new(false));
        w.open_dialog(cx, move |d, _, cx| {
            let field = field.clone();
            let owner = owner.clone();
            let path = path.clone();
            let invalid = invalid.clone();
            d.centered()
                .title(commands::centered(format!(
                    "⚠ {} #{} · {} (ms)",
                    tr("original_vo"),
                    slot + 1,
                    tr("delay")
                )))
                .child(div().child(tr("reference.warning")))
                .child(Input::new(&field))
                .when(invalid.get(), |d| {
                    d.child(div().child(tr("reference.invalid")))
                })
                .footer(commands::footer("OK", Some(tr("cancel")), cx))
                .on_ok(move |_, w, cx| {
                    let target = field.read(cx).value().trim().parse::<i64>();
                    let ok = owner
                        .update(cx, |this, cx| {
                            let Some(r) = &this.references[slot] else {
                                return true;
                            };
                            if r.path != path || r.delay.ms != ms {
                                return true;
                            }
                            let Ok(target) = target else { return false };
                            if target == ms {
                                return true;
                            }
                            this.apply_reference_delay(slot, Change::Set(target), w, cx);
                            this.references[slot]
                                .as_ref()
                                .is_some_and(|r| r.delay.ms == target)
                        })
                        .unwrap_or(true);
                    if !ok {
                        invalid.set(true);
                        w.refresh();
                    }
                    ok
                })
        });
    }

    fn request_delay(
        &mut self,
        slot: usize,
        change: Change,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(reference) = &self.references[slot] else {
            return;
        };
        let Some(target) = reference.delay.target(change) else {
            return;
        };
        if reference.delay.ms != 0 {
            self.apply_reference_delay(slot, change, w, cx);
            return;
        }
        let owner = cx.weak_entity();
        let path = reference.path.clone();
        let title = format!("⚠ {} #{} · {target:+} ms", tr("original_vo"), slot + 1);
        w.open_alert_dialog(cx, move |a, _, cx| {
            let owner = owner.clone();
            let path = path.clone();
            a.centered()
                .confirm()
                .title(commands::centered(title.clone()))
                .description(commands::centered(tr("reference.warning")))
                .footer(commands::footer(tr("delay"), Some(tr("cancel")), cx))
                .on_ok(move |_, w, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        if this.references[slot].as_ref().is_some_and(|r| {
                            r.path == path
                                && r.delay.ms == 0
                                && r.delay.target(change) == Some(target)
                        }) {
                            this.apply_reference_delay(slot, change, w, cx);
                        }
                    });
                    true
                })
        });
    }

    fn apply_reference_delay(
        &mut self,
        slot: usize,
        change: Change,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(reference) = &mut self.references[slot] else {
            return;
        };
        if reference.delay.apply(&mut reference.rows, change) {
            self.message = format!(
                "{} #{} · {:+} ms · {}",
                tr("original_vo"),
                slot + 1,
                reference.delay.ms,
                tr("save_project")
            );
            self.refresh_report(w, cx);
        } else {
            self.message = tr("reference.invalid").into();
        }
        cx.notify();
    }
}

impl Editor {
    fn sync_menu(
        view: &WeakEntity<Self>,
        slot: usize,
        mut menu: PopupMenu,
        w: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let Some(editor) = view.upgrade() else {
            return menu;
        };
        let e = editor.read(cx);
        let Some(r) = &e.references[slot] else {
            return menu;
        };
        let tc = e.tc;
        let ms = r.delay.ms;
        let active = e.current().0;
        let at = active + tc;
        let points = r.points.clone();
        let disabled = e.rows.is_empty() || points.get(&at) == Some(&ms);
        let time = e.display_time(active);
        let labels: Vec<_> = points
            .iter()
            .map(|(&t, &value)| (t, value, e.display_time(t.saturating_sub(tc))))
            .collect();
        let save = view.clone();
        menu = menu.scrollable(true).max_h(px(400.)).item(
            PopupMenuItem::new(format!("{} · {time} · {ms:+} ms", tr("sync.mark")))
                .disabled(disabled)
                .on_click(move |_, _, cx| {
                    let _ = save.update(cx, |this, cx| {
                        if let Some(r) = &mut this.references[slot] {
                            r.points.insert(at, ms);
                            this.message = tr("save_project").into();
                            cx.notify();
                        }
                    });
                }),
        );
        let base = points.first_key_value().map_or(0, |(_, v)| *v);
        for (t, value, time) in labels {
            let owner = view.clone();
            let label = format!(
                "{} · {value:+} ms · Δ {:+} ms",
                if t < tc {
                    format!("−{}", stamp(tc - t))
                } else {
                    time
                },
                value - base
            );
            menu = menu.submenu(label, w, cx, move |sub, _, _| {
                let go = owner.clone();
                let apply = owner.clone();
                let remove = owner.clone();
                sub.item(PopupMenuItem::new(tr("go_to")).disabled(t < tc).on_click(
                    move |_, w, cx| {
                        let _ = go.update(cx, |this, cx| {
                            let Some(pos) = t.checked_sub(this.tc) else {
                                return;
                            };
                            if let Some((i, _)) = wave_track::Track(this.nav.search.delivery)
                                .rows(&this.rows)
                                .min_by_key(|(_, r)| r.0.abs_diff(pos))
                            {
                                this.run(Select(i), w, cx);
                            }
                            this.timeline.cursor = Some(pos);
                            this.timeline.seek(pos);
                            this.video.edge = Some(pos);
                            cx.notify();
                        });
                    },
                ))
                .item(
                    PopupMenuItem::new(format!("{} · {value:+} ms", tr("delay")))
                        .disabled(value == ms)
                        .on_click(move |_, w, cx| {
                            let _ = apply.update(cx, |this, cx| {
                                this.request_delay(slot, Change::Set(value), w, cx)
                            });
                        }),
                )
                .separator()
                .item(
                    PopupMenuItem::new(tr("delete_del")).on_click(move |_, _, cx| {
                        let _ = remove.update(cx, |this, cx| {
                            if let Some(r) = &mut this.references[slot] {
                                r.points.remove(&t);
                                this.message = tr("save_project").into();
                                cx.notify();
                            }
                        });
                    }),
                )
            });
        }
        menu
    }

    fn memory_button(&self, slot: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        let best = translation_memory::automatic(&self.tm.hits, &self.current().2, Some(slot))
            .map(|(_, hit)| hit);
        let label = best.map_or_else(|| "TM".to_string(), |h| format!("TM {}%", h.score));
        ui_button(("memory", slot), cx)
            .compact()
            .indicate(best.is_some(), cx)
            .label(label)
            .tooltip(tr("tm.title"))
            .accessibility_label(tr("tm.title"))
            .disabled(self.rows.is_empty() || self.nav.mode.timing())
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |mut menu, w, cx| {
                let Some(editor) = view.upgrade() else {
                    return menu;
                };
                let e = editor.read(cx);
                let index = e.index;
                let session = e.prefs.session;
                let original = e.current().2.clone();
                let links = e.tm.links.clone();
                let failed = e.tm.failed.clone();
                let empty = e.tm.empty.clone();
                let pending = e.tm.pending || (e.tm.reading && e.tm.hits[slot].is_empty());
                let light = e.prefs.light;
                let matches = e.tm.hits[slot].clone();
                let folder = view.clone();
                let add = view.clone();
                let reload = view.clone();
                let unlink = view.clone();
                menu = menu.scrollable(true).max_h(px(400.)).item(
                    PopupMenuItem::new(tr("tm.add")).on_click(move |_, w, cx| {
                        let _ = add.update(cx, |this, cx| this.pick_memory(w, cx));
                    }),
                );
                menu = menu.item(
                    PopupMenuItem::new(if e.tm.scanning {
                        tr("video.loading")
                    } else {
                        tr("tm.folder")
                    })
                    .disabled(e.tm.scanning)
                    .on_click(move |_, w, cx| {
                        let _ = folder.update(cx, |this, cx| this.pick_series(w, cx));
                    }),
                );
                if !links.is_empty() {
                    menu = menu.submenu(
                        format!(
                            "{} · {}{}",
                            tr("tm.links"),
                            links.len(),
                            if failed.is_empty() { "" } else { " ⚠" }
                        ),
                        w,
                        cx,
                        move |mut sub, _, _| {
                            let refresh = reload.clone();
                            sub = sub
                                .scrollable(true)
                                .max_h(px(360.))
                                .item(PopupMenuItem::new(tr("tm.refresh")).on_click(
                                    move |_, _, cx| {
                                        let _ =
                                            refresh.update(cx, |this, cx| this.reload_memory(cx));
                                    },
                                ))
                                .separator();
                            for path in &links {
                                let owner = unlink.clone();
                                let file = path.clone();
                                if let Some(reason) = failed.get(path) {
                                    sub = sub.label(format!("⚠ {reason}"));
                                } else if empty.contains(path) {
                                    sub = sub.label(tr("no_results"));
                                }
                                let label = format!(
                                    "{}{} · {}",
                                    if failed.contains_key(path) {
                                        "⚠ "
                                    } else {
                                        ""
                                    },
                                    tr("tm.unlink"),
                                    path.parent()
                                        .and_then(|p| p.file_name())
                                        .map(|p| PathBuf::from(p)
                                            .join(path.file_name().unwrap_or_default()))
                                        .unwrap_or_else(|| path.clone())
                                        .display()
                                );
                                sub = sub.item(PopupMenuItem::new(label).on_click(
                                    move |_, _, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            this.tm.links.retain(|p| p != &file);
                                            this.message = tr("save_project").into();
                                            this.reload_memory(cx);
                                        });
                                    },
                                ));
                            }
                            sub
                        },
                    );
                }
                menu = menu.separator();
                if pending {
                    return menu.label(tr("video.loading"));
                }
                if matches.iter().all(|h| h.text == original) {
                    return menu.label(tr("no_results"));
                }
                let width = (f32::from(w.viewport_size().width) - 48.).clamp(220., 960.);
                menu = menu
                    .label(tr("tm.title"))
                    .inline_submenu_arrow()
                    .min_w(px(width))
                    .max_w(px(width))
                    .max_h(w.viewport_size().height * 0.6)
                    .scrollable(true);
                for hit in matches.into_iter().filter(|h| h.text != original) {
                    let context = hit.context(tr("tm.current"), false);
                    let preview = format!(
                        "{}% · {}\n{}\n\n{}",
                        hit.score,
                        context,
                        hit.differences(),
                        hit.text
                    );
                    let context = hit.context(tr("tm.current"), true);
                    let text = hit.text.clone();
                    let count = hit.count;
                    let score = hit.score;

                    let owner = view.clone();
                    let before = original.clone();
                    menu = menu.item(
                        PopupMenuItem::element(move |_, cx| {
                            div()
                                .flex()
                                .flex_col()
                                .w(px(width - 72.))
                                .py_2()
                                .gap_1()
                                .text_size(px(13.))
                                .line_height(px(19.))
                                .whitespace_normal()
                                .child(div().child(memory_ui::source_text(
                                    &hit,
                                    light,
                                    &format!("{score}% · {count}×   "),
                                )))
                                .child(
                                    div()
                                        .text_color(cx.theme().link)
                                        .child(status_line::single_line(&hit.text)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(context.clone()),
                                )
                        })
                        .on_click(move |_, w, cx| {
                            let owner = owner.clone();
                            let before = before.clone();
                            let text = text.clone();
                            let preview = preview.clone();
                            w.open_alert_dialog(cx, move |a, _, cx| {
                                let owner = owner.clone();
                                let before = before.clone();
                                let text = text.clone();
                                a.centered()
                                    .confirm()
                                    .title(commands::centered(tr("tm.title")))
                                    .description(commands::centered(preview.clone()))
                                    .footer(commands::footer(tr("replace"), Some(tr("cancel")), cx))
                                    .on_ok(move |_, w, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            if this.prefs.session != session
                                                || this.index != index
                                                || this.nav.mode.timing()
                                                || this.text.read(cx).value().as_ref() != before
                                                || this
                                                    .rows
                                                    .get(index)
                                                    .is_none_or(|r| r.2 != before)
                                            {
                                                return;
                                            }
                                            this.insert_translation(text.clone(), w, cx);
                                        });
                                        true
                                    })
                            });
                        }),
                    );
                }
                menu
            })
    }
}
