use super::*;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
gpui_kit::actions!(vss, [ToggleMenu]);

pub fn bind_menu(cx: &mut App) {
    if cfg!(target_os = "macos") {
        use gpui_kit::component::input;
        cx.bind_keys([
            KeyBinding::new("cmd-z", input::Undo, Some("VssEditor")),
            KeyBinding::new("cmd-shift-z", input::Redo, Some("VssEditor")),
        ]);
        return;
    }
    cx.bind_keys([
        KeyBinding::new("alt", ToggleMenu, Some("VssEditor")),
        KeyBinding::new("f10", ToggleMenu, Some("VssEditor")),
    ]);
}

pub fn compact(width: f32, menu_width: f32, title_width: f32) -> bool {
    // Limit the space reserved for unusually long filenames.
    width < 2. * (menu_width + 10.) + title_width.clamp(80., 320.) + 20.
}

fn adjacent_menu(current: usize, direction: isize) -> usize {
    (current as isize + direction).rem_euclid(HEADERS.len() as isize) as usize
}

pub const HEADERS: [&str; 7] = [
    "file", "edit", "view", "playback", "tools", "settings", "help",
];
pub(super) const MENUS: [&[(&str, &str)]; 7] = [
    &[
        ("new", "new_project"),
        ("project", "open_project"),
        ("recent", "open_recent"),
        ("properties", "project_properties"),
        ("write", "save_project"),
        ("save", "save"),
        ("as", "save_as"),
        ("folder", "open_project_folder"),
        ("close", "close"),
        ("", ""),
        ("open", "open_subtitle"),
        ("translate", "translate"),
        ("tracks", "subtitles_from_the_movie"),
        ("ref", "open_reference_vo"),
        ("ref2", "open_reference_vo_2"),
        ("media", "open_movie_or_audio"),
        ("", ""),
        ("preset", "load_preset"),
        ("", ""),
        ("exit", "exit"),
    ],
    &[
        ("undo", "undo"),
        ("redo", "redo"),
        ("", ""),
        ("find", "find"),
        ("again", "find_next"),
        ("goto", "goto"),
        ("", ""),
        ("delay", "delay"),
    ],
    &[
        ("zoom_in", "zoom_in"),
        ("zoom_out", "zoom_out"),
        ("zoom_cue", "zoom_selection"),
        ("zoom_reset", "zoom_all"),
        ("", ""),
        ("refs", "show_hide_reference_vo"),
        ("video", "show_hide_video"),
        ("cinema", "full_screen"),
        ("scene", "show_hide_scene_change"),
        ("frames", "change_the_time_format"),
        ("", ""),
        ("silent", "show_silent_zones"),
        ("wave_vo2", "prefer_vo_2_on_waveform"),
        ("speaker_bars", "show_speaker_bars"),
        ("", ""),
        ("logs", "show_hide_logs"),
    ],
    &[
        ("play", "play"),
        ("stop", "stop"),
        ("pause", "pause"),
        ("loop", "loop"),
        ("next", "next_subtitle"),
        ("prev", "previous_subtitle"),
        ("end", "play_to_end"),
        ("", ""),
        ("rate", "playback_rate"),
    ],
    &[
        ("speech", "speech_to_text_2"),
        ("isolate", "isolate_vocals_slow_3"),
        ("voices", "speaker_diarization_2"),
        ("", ""),
        ("join_all", "remove_line_breaks"),
        ("merge_sentences", "merge_sentences"),
        ("split_dialogs", "split_all_dialogues"),
        ("", ""),
        ("docx", "dialogue_list_docx"),
        ("", ""),
        ("js_check", "error_report"),
    ],
    &[],
    &[
        ("check_release", "updates.check"),
        ("notify_release", "updates.notify"),
        ("auto_download", "updates.download"),
        ("update_folder", "updates.folder"),
        ("", ""),
        ("about", "about"),
    ],
];
#[derive(Default)]
pub struct State {
    pub(crate) native: native_menu::State,
    pub checking_release: bool,
    pub checking_js: bool,
    pub nf_preview: std::rc::Weak<std::cell::Cell<Option<(usize, u64, u64)>>>,
    pub(super) report: std::rc::Weak<std::cell::RefCell<plugins::ReportView>>,
    pub spell_generation: u64,
    menu_focus: Option<FocusHandle>,
    pub menu: Option<(usize, Entity<PopupMenu>)>,
    pub logs: bool,
    pub messages: Vec<String>,
    pub scenes: bool,
    pub search: super::search::State,
    pub project: Option<PathBuf>,
    pub legacy: bool,
    pub requested_track: Option<usize>,
    pub project_extra: Vec<(&'static str, String)>,
    pub alert: bool,
    pub range: Option<(u64, u64)>,
    pub mode: list_edit::WorkMode,
    pub repeat: bool,
    pub resume: Option<(u64, u64)>,
    pub rate: Option<u64>,
    pub until_end: bool,
}
impl Editor {
    pub fn toggle_menu(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.nav.menu.is_some() {
            if let Some(focus) = self.nav.menu_focus.take() {
                w.focus(&focus, cx);
            }
            self.close_menu(cx);
        } else if !w.has_active_dialog(cx) && !self.nav.alert {
            self.show_menu(0, w, cx);
        }
    }
    pub fn step_menu(&mut self, direction: isize, w: &mut Window, cx: &mut Context<Self>) {
        if let Some((i, _)) = &self.nav.menu {
            let next = adjacent_menu(*i, direction);
            self.show_menu(next, w, cx);
        } else {
            cx.propagate();
        }
    }
    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.nav.menu_focus = None;
        self.nav.menu = None;
        cx.notify()
    }
    pub fn header(
        &self,
        i: usize,
        label: &'static str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = match i {
            0 => "file-menu",
            5 => "settings",
            _ => label,
        };
        let menu = self.nav.menu.as_ref().filter(|(index, _)| *index == i);
        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .h(px(30.))
            .w(px(width))
            .flex_none()
            .justify_center()
            .text_size(px(14.))
            .whitespace_nowrap()
            .rounded(px(6.))
            .cursor_pointer()
            .map(|tile| controls::palette(menu.is_some(), cx).tile(tile))
            .test_support()
            .child(tr(label))
            .on_hover(cx.listener(move |this, over: &bool, w, cx| {
                if *over && this.nav.menu.is_some() {
                    this.show_menu(i, w, cx)
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, w, cx| this.show_menu(i, w, cx)),
            )
            .when_some(menu, |d, (_, popup)| {
                d.child(
                    deferred(div().absolute().left_0().top(px(30.)).child(popup.clone()))
                        .with_priority(2),
                )
            })
            .into_any_element()
    }
    pub(super) fn menu_flags(&self, id: &str) -> (bool, bool) {
        let disabled = match id {
            "check_release" => self.nav.checking_release,
            "delay" | "merge_sentences" | "split_dialogs" if self.nav.mode.locked() => true,
            "write" => self.prefs.source.is_none(),
            "tracks" => true,
            "js_check" => self.nav.checking_js || self.rows.is_empty(),
            "docx" => self.ass.is_none(),
            "voice_test" => {
                self.loading
                    || self.audio.is_none()
                    || self.rows.is_empty()
                    || self.prefs.installing
            }
            "isolate" => {
                !cfg!(windows)
                    || self.loading
                    || self.audio.is_none()
                    || self.jobs[2].is_some()
                    || self.prefs.installing
            }
            "speech" => {
                self.nav.mode.locked()
                    || self.loading
                    || self.audio.is_none()
                    || self.jobs[2].is_some()
                    || self.prefs.installing
            }
            "cinema" | "video" => !self.streams.video,
            "redo" => self
                .redo
                .last()
                .is_none_or(|(_, rows, _)| !self.nav.mode.permits_history(&self.rows, rows)),
            "folder" => self.project_folder().is_none(),
            _ => false,
        };
        let checked = match id {
            "notify_release" => self.prefs.notify_release,
            "auto_download" => self.prefs.auto_download,
            "loop" => self.nav.repeat,
            "silent" => self.prefs.wave.silent,
            "wave_vo2" => self.prefs.wave_vo2,
            "speaker_bars" => !self.prefs.hide_speaker_bars,
            "logs" => self.nav.logs,
            "scene" => self.nav.scenes,
            "refs" => self.prefs.hidden & 48 == 0 && self.references.iter().any(Option::is_some),
            "video" => !self.video.hidden && self.streams.video,
            _ => false,
        };
        (disabled, checked)
    }
    pub(super) fn menu_model(
        &self,
        i: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<PopupMenu> {
        let view = cx.weak_entity();
        PopupMenu::build(w, cx, |mut m, w, ctx| {
            if let Some(focus) = self.nav.menu_focus.clone() {
                m = m.action_context(focus)
            }
            if i == 5 {
                return self.settings_menu(m, w, ctx, view.clone());
            }
            for &(id, label) in MENUS[i] {
                let v = view.clone();
                let title = tr(if id == "auto_download" && updates::installed() { "updates.auto" } else { label });
                m = match id {
                    "" => m.separator(),
                    "recent" => {
                        let paths = self.prefs.recent.clone();
                        m.submenu(title, w, ctx, move |mut sub, _, _| {
                            for path in &paths {
                                let v = v.clone();
                                let path = path.clone();
                                sub = sub.item(
                                    PopupMenuItem::new(path.display().to_string()).on_click(
                                        move |_, w, cx| {
                                            let _ = v.update(cx, |this, cx| {
                                                this.open_project(path.clone(), w, cx)
                                            });
                                        },
                                    ),
                                );
                            }
                            for (label, dead) in
                                [("clear_list", false), ("clear_dead_entries", true)]
                            {
                                let v = v.clone();
                                sub = sub.item(PopupMenuItem::new(tr(label)).on_click(
                                    move |_, _, cx| {
                                        let _ = v.update(cx, |this, cx| {
                                            if !dead {
                                                this.prefs.recent.clear();
                                                this.persist_settings(cx);
                                                return;
                                            }
                                            let paths = this.prefs.recent.clone();
                                            let task = cx.background_executor().spawn(async move {
                                                paths
                                                    .into_iter()
                                                    .filter(|p| matches!(p.try_exists(), Ok(false)))
                                                    .collect::<Vec<_>>()
                                            });
                                            cx.spawn(async move |weak, cx| {
                                                let missing = task.await;
                                                let _ = weak.update(cx, |this, cx| {
                                                    this.prefs
                                                        .recent
                                                        .retain(|p| !missing.contains(p));
                                                    this.persist_settings(cx);
                                                });
                                            })
                                            .detach();
                                        });
                                    },
                                ));
                            }
                            sub
                        })
                    }
                    "tracks" if !self.streams.subtitles.is_empty() => {
                        let tracks = self.streams.subtitles.clone();
                        m.submenu(title, w, ctx, move |mut sub, _, _| {
                            for (n, t) in tracks.iter().enumerate() {
                                let v = v.clone();
                                sub = sub.item(
                                    PopupMenuItem::new(t.label.clone())
                                        .disabled(t.extension().is_none())
                                        .on_click(move |_, w, cx| {
                                            let _ = v
                                                .update(cx, |this, cx| this.run(Extract(n), w, cx));
                                        }),
                                );
                            }
                            sub
                        })
                    }
                    "rate" => {
                        let rate = self.nav.rate.unwrap_or(100);
                        m.submenu(title, w, ctx, move |mut sub, _, _| {
                            for n in [100, 90, 80, 70, 60] {
                                let v = v.clone();
                                sub = sub.item(
                                    PopupMenuItem::new(format!("{n}%"))
                                        .checked(rate == n)
                                        .on_click(move |_, w, cx| {
                                            let _ = v.update(cx, |this, cx| {
                                                this.nav.rate = Some(n);
                                                if this.playhead.is_some() {
                                                    this.pause();
                                                    this.run(Play, w, cx)
                                                }
                                                cx.notify()
                                            });
                                        }),
                                );
                            }
                            sub
                        })
                    }
                    _ => {
                        let (disabled, checked) = self.menu_flags(id);
                        let key = self.hint(id);
                        let item = if key.is_empty() {
                            PopupMenuItem::new(title)
                        } else {
                            let shortcut = key.to_owned();
                            PopupMenuItem::element(move |_, _| {
                                div()
                                    .flex()
                                    .flex_grow(1.)
                                    .items_center()
                                    .justify_between()
                                    .gap_5()
                                    .whitespace_nowrap()
                                    .child(title)
                                    .child(div().flex_none().child(shortcut.clone()))
                            })
                            .accessibility_label(title)
                        };
                        m.item(item.disabled(disabled).checked(checked).on_click(
                            move |_, w, cx| {
                                let _ = v.update(cx, |this, cx| this.command(id, w, cx));
                            },
                        ))
                    }
                };
            }
            m
        })
    }
    fn show_menu(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog || self.modal() || self.nav.menu.as_ref().is_some_and(|(idx, _)| *idx == i) {
            return;
        }
        if self.nav.menu.is_none() {
            self.nav.menu_focus = w.focused(cx);
        }
        let menu = self.menu_model(i, w, cx);
        let weak = cx.weak_entity();
        w.subscribe(&menu, cx, move |source, _: &DismissEvent, _, cx| {
            let _ = weak.update(cx, |this, cx| {
                if this
                    .nav
                    .menu
                    .as_ref()
                    .is_some_and(|(_, active)| active == &source)
                {
                    this.close_menu(cx)
                }
            });
        })
        .detach();
        menu.focus_handle(cx).focus(w, cx);
        self.nav.menu = Some((i, menu));
        cx.notify()
    }
    pub fn command(&mut self, id: &'static str, w: &mut Window, cx: &mut Context<Self>) {
        if self.nav.mode.locked() && matches!(id, "delay" | "speech") {
            return;
        }
        match id {
            "new" | "close" | "exit" => self.discard(w, cx, move |this, w, cx| {
                if id == "exit" {
                    w.remove_window();
                    return;
                }
                this.reset_project(w, cx);
                if id == "new" {
                    this.command("properties", w, cx)
                }
            }),
            "properties" => {
                self.project_setup = true;
                self.message.clear();
                let value = self.display_time(self.tc);
                self.tc_field.update(cx, |f, cx| f.set_value(value, w, cx));
                w.focus(&self.cinema_focus, cx);
            }
            "folder" => {
                if let Some(path) = self.project_folder() {
                    cx.open_with_system(&path);
                }
            }
            "project" | "preset" | "write" => self.pick_config(id, w, cx),
            "translate" => self.run(NewTranslation, w, cx),
            "ref" | "ref2" => self.run(ReferenceFile((id == "ref2") as usize), w, cx),
            "as" => self.run(Save, w, cx),
            "save" => {
                if let Some(path) = self.prefs.source.clone().filter(|p| self.ass.is_none() || web::extension(p) == Some("ass")) {
                    self.finish(Save, Some(path), w, cx)
                } else {
                    self.run(Save, w, cx)
                }
            }
            "redo" => {
                if self
                    .redo
                    .last()
                    .is_some_and(|(_, rows, _)| self.nav.mode.permits_history(&self.rows, rows))
                    && self.draft(cx).as_ref().ok() == Some(self.current())
                    && let Some((i, rows, template)) = self.redo.pop()
                {
                    self.tm.invalidate();
                    self.stop();
                    if let Some((ass, name)) = template {
                        self.ass = Some(ass);
                        self.name = name;
                    }
                    self.history
                        .push((self.index, std::mem::replace(&mut self.rows, rows)));
                    self.selection = Default::default();
                    self.index = i;
                    self.dirty = true;
                    self.video.invalidate();
                    self.load(w, cx);
                    if !self.rows.is_empty() {
                        self.refresh_filter();
                        self.scroll_row(i);
                    }
                }
            }
            "delay" if self.list_focus.is_focused(w) || !self.selection.rows.is_empty() => {
                self.input_command("selection_delay", w, cx)
            }
            "find" => self.open_find(w, cx),
            "goto" => self.open_goto(w, cx),
            "delay" => self.input_command(id, w, cx),
            "again" => self.again(w, cx),
            "refs" => {
                if self.prefs.hidden & 48 == 48 {
                    self.prefs.hidden &= !48
                } else {
                    self.prefs.hidden |= 48
                }
                self.persist_settings(cx)
            }
            "wave_vo2" => {
                self.prefs.wave_vo2 = !self.prefs.wave_vo2;
                self.persist_settings(cx);
            }
            "speaker_bars" => {
                self.prefs.hide_speaker_bars = !self.prefs.hide_speaker_bars;
                self.persist_settings(cx);
            }
            "silent" => {
                self.prefs.wave.silent = !self.prefs.wave.silent;
                self.persist_settings(cx);
            }
            "logs" => self.nav.logs = !self.nav.logs,
            "scene" => {
                self.nav.scenes = !self.nav.scenes;
                self.video.invalidate();
                self.video.target = None;
            }
            "pause" => {
                if self.nav.resume.is_some() {
                    self.run(Play, w, cx)
                } else {
                    self.pause()
                }
            }
            "loop" => {
                self.nav.repeat = !self.nav.repeat;
                if self.nav.repeat {
                    self.nav.resume = None;
                    self.run(Play, w, cx);
                }
            }
            "end" => {
                self.nav.repeat = false;
                self.nav.until_end = true;
                self.run(Play, w, cx)
            }
            "js_check" => self.check_plugins(w, cx),
            "speech" => self.open_speech(w, cx),
            "voice_test" => self.voice_test(w, cx),
            "isolate" => self.open_isolation(w, cx),
            "voices" => self.toggle_voices(w, cx),
            "join_all" => self.list_edit(list_edit::Edit::JoinAll, w, cx),
            "merge_sentences" => self.list_edit(list_edit::Edit::MergeSentences, w, cx),
            "split_dialogs" => self.list_edit(list_edit::Edit::SplitAll, w, cx),
            "docx" => self.open_dialogue(w, cx),
            "check_release" => self.check_release(true, false, w, cx),
            "update_folder" => commands::open_folder(speakers::home().join("Updates"),cx,|_,_|{}),
            "notify_release" | "auto_download" => {
                if id == "notify_release" {
                    self.prefs.notify_release = !self.prefs.notify_release;
                } else {
                    self.prefs.auto_download = !self.prefs.auto_download;
                    if !self.prefs.auto_download { *updates::PENDING.lock().unwrap() = None; }
                }
                self.persist_settings(cx);
                if (id == "auto_download" && self.prefs.auto_download) || (id == "notify_release" && self.prefs.notify_release) {
                    self.check_release(false, false, w, cx);
                }
            }
            "about" => {
                let icon = shell::about_icon();
                let copied = std::rc::Rc::new(std::cell::Cell::new(false));
                w.open_dialog(cx, move |a, w, cx| {
                    let muted = cx.theme().muted_foreground;
                    let blue = rgb(if cx.theme().mode.is_dark() {
                        0x79baff
                    } else {
                        0x075eb6
                    });
                    let action = |id: &'static str, label: String, size: f32| {
                        ui_button(id, cx)
                            .h(px(24.))
                            .px_1()
                            .accessibility_label(label.clone())
                            .child(div().text_size(px(size)).text_color(blue).child(label))
                    };
                    let link = |id: &'static str, label: &'static str, url: &'static str| {
                        action(id, format!("{label} ↗"), 13.)
                            .tooltip(url.trim_start_matches("mailto:"))
                            .on_click(move |_, _, cx| cx.open_url(url))
                    };
                    let rule = || {
                        div()
                            .w_full()
                            .h(px(1.))
                            .flex_none()
                            .bg(controls::overlay(cx, 0.22))
                    };
                    let row = |name: &'static str, author: &'static str| {
                        bar().child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(name),
                                )
                                .child(div().text_size(px(12.)).text_color(muted).child(author)),
                        )
                    };
                    let revision = env!("VSS_REV");
                    let copy = copied.clone();
                    let commit = action(
                        "copy-revision",
                        if copied.get() {
                            format!("{revision} ✓")
                        } else {
                            revision.to_owned()
                        },
                        12.,
                    )
                    .tooltip(tr("copy_commit_id"))
                    .on_click(move |_, w, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(revision.to_owned()));
                        copy.set(true);
                        w.refresh()
                    });
                    let build = bar()
                        .gap_1()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(format!("{} ·", updates::VERSION))
                        .child(commit)
                        .child(concat!("· ", env!("CARGO_PKG_AUTHORS")));
                    let header = div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .flex_none()
                        .child(
                            img(icon.clone())
                                .size(px(72.))
                                .object_fit(ObjectFit::Contain),
                        )
                        .child(
                            div()
                                .mt_2()
                                .text_size(px(20.))
                                .font_weight(FontWeight::BOLD)
                                .child("VisualSubSync RS"),
                        )
                        .child(build)
                        .child(
                            action("rs-license", format!("{} ↗", tr("rs_code_license")), 13.)
                                .on_click(|_, _, cx| {
                                    let lookup = cx.background_executor().spawn(async {
                                        let exe = std::env::current_exe().ok()?;
                                        let dir = exe.parent()?;
                                        let root = if dir.ends_with("bin") {
                                            dir.parent()?
                                        } else {
                                            dir
                                        };
                                        [
                                            dir.join("licenses"),
                                            root.join("licenses"),
                                            root.join("share/doc/io.github.gru123.VisualSubSyncRS/licenses"),
                                        ]
                                        .into_iter()
                                        .find(|path| path.join("VisualSubSync-RS.txt").is_file())
                                    });
                                    cx.spawn(async move |cx| {
                                        let folder = lookup.await;
                                        cx.update(|cx| match folder {
                                            Some(path) => cx.open_with_system(&path),
                                            None => cx.open_url("https://github.com/gru123/VisualSubSync-RS/blob/main/docs/licenses.md"),
                                        });
                                    }).detach();
                                }),
                        );
                    let original = row("VisualSubSync", "Christophe Paris (ToffParis)")
                        .child(link(
                            "vss-home",
                            tr("homepage"),
                            "https://www.visualsubsync.org/",
                        ))
                        .child(link(
                            "vss-source",
                            "SourceForge",
                            "https://sourceforge.net/projects/visualsubsync/",
                        ));
                    let spirit = row("1.0.2016.1204", "Spirit · 2012–2016").child(link(
                        "spirit-mail",
                        "Email",
                        "mailto:hiddenspirit@gmail.com",
                    ));
                    let enhanced = row("Enhanced", "Red5goahead, Rock3r").child(link(
                        "enhanced",
                        "GitHub",
                        "https://github.com/Red5goahead/VisualSubSync-Enhanced",
                    ));
                    let greek = row("2.x.x.x", tr("greek_edition")).child(link(
                        "greek",
                        "SourceForge",
                        "https://sourceforge.net/projects/visualsubsync-2-x-x-x/",
                    ));
                    let baguette = row("Baguette", "ChippedW").child(link(
                        "baguette",
                        "GitHub",
                        "https://github.com/ChippedW/VisualSubSync_Baguette",
                    ));
                    let thanks = bar().justify_center().child(link(
                        "subtitle-edit",
                        tr("about.subtitle_edit"),
                        "https://www.nikse.dk/subtitleedit",
                    ));
                    let credits = div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(muted)
                                .child(tr("built_on_the_work_of")),
                        )
                        .children([original, spirit, enhanced, greek, baguette]);
                    let body = div()
                        .id("about-content")
                        .max_h((w.viewport_size().height - px(150.)).max(px(100.)))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .px_2()
                        .child(header)
                        .child(rule())
                        .child(credits)
                        .child(rule())
                        .child(thanks);
                    a.centered()
                        .w(px(420.))
                        .pt(px(24.))
                        .child(body)
                        .footer(commands::footer("OK", None, cx))
                });
            }
            _ => {
                self.dispatch_shortcut(id, w, cx);
            }
        }
        cx.notify()
    }
}

#[cfg(test)]
mod tests {
    use super::{HEADERS, MENUS, i18n, tr};

    #[test]
    fn title_space_and_menu_wrap() {
        assert!(!super::compact(1120., 410., 140.));
        assert!(super::compact(960., 410., 245.));
        assert!(!super::compact(1920., 410., 2000.));
        assert_eq!(super::adjacent_menu(0, -1), HEADERS.len() - 1);
        assert_eq!(super::adjacent_menu(HEADERS.len() - 1, 1), 0);
    }

    #[test]
    fn bilingual_menus() {
        use i18n::{Language, select};
        select(Language::En);
        assert_eq!(
            HEADERS.map(tr),
            [
                "File", "Edit", "View", "Playback", "Tools", "Settings", "Help"
            ]
        );
        for &(id, label) in MENUS.iter().flat_map(|m| m.iter()) {
            if !id.is_empty() {
                assert_ne!(tr(label), label, "{id}");
            }
        }
        select(Language::Pl);
        assert_eq!(
            HEADERS.map(tr),
            [
                "Plik",
                "Edycja",
                "Widok",
                "Odtwarzanie",
                "Narzędzia",
                "Ustawienia",
                "Pomoc"
            ]
        );
    }
}
