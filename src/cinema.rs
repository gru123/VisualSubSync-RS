use super::*;
pub(super) struct Draft {
    text: Entity<TextareaState>,
    actor: Entity<InputState>,
    names: Vec<String>,
    error: Option<&'static str>,
}

fn movie_key<'a>(key: &'a str, chord: &str, fullscreen: &str, stop: &str) -> &'a str {
    if chord == "Escape" || chord == fullscreen {
        "exit"
    } else if chord == stop {
        "stop"
    } else {
        key
    }
}

fn next_rate(rate: u64) -> u64 {
    match rate {
        100 => 200,
        200 => 400,
        400 => 800,
        _ => 100,
    }
}

// A forced narrative can be visible at the same time as dialogue.
fn fn_end(start: u64, duration: u64, limit: u64, ass: bool) -> Option<u64> {
    let end = start.saturating_add(duration).min(limit);
    (end.saturating_sub(start) >= if ass { 10 } else { 1 }).then_some(end)
}

fn fn_cue(
    rows: &[Cue],
    ass: Option<&Ass>,
    start: u64,
    end: u64,
    text: String,
    actor: String,
) -> (usize, Cue) {
    let index = rows.partition_point(|row| row.0 <= start);
    // ASS encoding walks source Dialogue lines in order. Reuse an adjacent template.
    let event = ass.map(|doc| {
        let mut event = rows
            .get(index)
            .or_else(|| rows.last())
            .and_then(|row| row.3.clone())
            .unwrap_or_else(|| doc.blank_event());
        event.actor.clear();
        event.voice = None;
        event.scene = false;
        event
    });
    let mut cue = Cue(start, end, text, event);
    cue.ensure_actor().actor = actor;
    cue.ensure_actor().delivery = Delivery::Both;
    (index, cue)
}

impl Editor {
    fn begin_fn(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.prefs.paused.is_none() || self.nav.mode.locked() {
            return;
        }
        let text = cx.new(|cx| TextareaState::new(w, cx));
        let actor = cx.new(|cx| InputState::new(w, cx).placeholder(tr("actor_name")));
        let names = self
            .rows
            .iter()
            .filter_map(|row| row.3.as_ref())
            .map(|e| e.actor.as_str())
            .filter(|n| !n.is_empty())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(str::to_owned)
            .collect();
        text.update(cx, |field, cx| field.focus(w, cx));
        self.video.native.as_mut().unwrap().draft = Some(Draft {
            text,
            actor,
            names,
            error: None,
        });
        cx.notify();
    }
    fn save_fn(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<(), &'static str> {
        let start = self.prefs.paused.ok_or("pause_2")?;
        let draft = self.video.native.as_ref().unwrap().draft.as_ref().unwrap();
        let text = draft.text.read(cx).value().trim().to_owned();
        let actor = draft.actor.read(cx).value().trim().to_owned();
        if text.is_empty() || (self.ass.is_none() && text.lines().any(|l| l.trim().is_empty())) {
            return Err("cinema.invalid_text");
        }
        if actor.contains(['\r', '\n']) || (self.ass.is_some() && actor.contains(',')) {
            return Err("actor_names_cannot_contain_commas_or_line_breaks");
        }
        let limit = match self.streams.duration_ms {
            0 => self.timeline.duration(),
            n => n,
        }
        .min(35_999_999_999 - self.tc);
        let end = fn_end(start, self.prefs.rules.duration, limit, self.ass.is_some())
            .ok_or("not_enough_space_for_a_subtitle_move_the")?;
        let (index, cue) = fn_cue(&self.rows, self.ass.as_ref(), start, end, text, actor);
        self.checkpoint();
        self.index = index;
        self.rows.insert(self.index, cue);
        self.refresh_filter();
        self.selection = Default::default();
        self.load(w, cx);
        self.seek_movie(start);
        Ok(())
    }
    fn fn_form(&self, draft: &Draft, cx: &Context<Self>) -> Div {
        let actor = draft.actor.clone();
        let mut names = bar().id("fn-actors").w_full().overflow_x_scroll();
        for (i, name) in draft.names.iter().enumerate() {
            let field = actor.clone();
            let value = name.clone();
            names = names.child(ui_button(("fn-name", i), cx).label(value.clone()).on_click(
                move |_, w, cx| field.update(cx, |f, cx| f.set_value(value.clone(), w, cx)),
            ));
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                bar()
                    .child(self.display_time(self.movie_time()))
                    .child(
                        div()
                            .flex_1()
                            .h(px(68.))
                            .child(Textarea::new(&draft.text).accessibility_id("fn-text")),
                    )
                    .child(
                        div()
                            .w(px(160.))
                            .child(Input::new(&actor).aria_label(tr("actor"))),
                    )
                    .child(ui_button("fn-cancel", cx).label(tr("cancel")).on_click(
                        cx.listener(|this, _, w, cx| this.movie_action("cancel-fn", w, cx)),
                    ))
                    .child(
                        ui_button("fn-save", cx)
                            .primary()
                            .label(tr("add_subtitle"))
                            .on_click(
                                cx.listener(|this, _, w, cx| this.movie_action("save-fn", w, cx)),
                            ),
                    ),
            )
            .when(!draft.names.is_empty(), |d| d.child(names))
            .when_some(draft.error, |d, key| d.child(tr(key)))
    }

    pub fn start_cinema(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.init_native(w, cx);
        if self.video.native.is_none() {
            self.message = "full_screen_playback_requires_a_video_and_libmpv".into();
            cx.notify();
            return;
        }
        if !self.streams.audio.is_empty() && self.audio.is_none() {
            self.message = "select_an_audio_track".into();
            cx.notify();
            return;
        }
        if let Err(e) = self.act(Apply, None, w, cx) {
            self.message = e;
            cx.notify();
            return;
        }
        self.message.clear();
        if self.prefs.on_play
            && let Err(e) = self.scheduled_save(cx)
        {
            self.message = e;
            cx.notify();
            return;
        }
        self.stop();
        self.prefs.cinema = true;
        if let Some(native) = &self.video.native
            && native.cinema_scale != 100
        {
            native.apply_subtitle_scale(native.cinema_scale);
        }
        self.prefs.paused = None;
        self.prefs.was_full = w.is_fullscreen();
        if !self.prefs.was_full {
            w.toggle_fullscreen()
        }
        w.focus(&self.cinema_focus, cx);
        self.video.invalidate();
        self.seek_movie(self.current().0);
        cx.notify()
    }
    pub fn leave_cinema(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.stop();
        self.prefs.cinema = false;
        if let Some(native) = &mut self.video.native {
            native.draft = None;
            native.cinema_rate = None;
            if native.muted {
                native.set_mute(false);
            }
        }
        if let Some(native) = &self.video.native
            && native.cinema_scale != 100
        {
            native.apply_subtitle_scale(100);
        }
        self.prefs.scrub = None;
        self.video.invalidate();
        if !self.prefs.was_full && w.is_fullscreen() {
            w.toggle_fullscreen()
        }
        w.focus(&self.list_focus, cx);
        cx.notify()
    }
    fn movie_time(&self) -> u64 {
        self.prefs
            .scrub
            .or(self.prefs.paused)
            .or(self.playhead)
            .or(self.video.target)
            .unwrap_or_default()
    }
    fn seek_movie(&mut self, at: u64) {
        self.prefs.scrub = None;
        let paused = self.prefs.paused.is_some();
        self.prefs.paused = paused.then_some(at);
        self.playhead = None;
        self.native_seek(at, (!paused).then_some(u64::MAX));
    }
    fn movie_action(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        let t = self.movie_time();
        let duration = self.streams.duration_ms.max(self.timeline.duration());
        match key {
            "add-fn" => return self.begin_fn(w, cx),
            "save-fn" | "cancel-fn" => {
                if key == "save-fn"
                    && let Err(error) = self.save_fn(w, cx)
                {
                    self.video
                        .native
                        .as_mut()
                        .unwrap()
                        .draft
                        .as_mut()
                        .unwrap()
                        .error = Some(error);
                    cx.notify();
                    return;
                }
                self.video.native.as_mut().unwrap().draft = None;
            }
            "mute" => {
                if let Some(native) = &mut self.video.native {
                    native.set_mute(!native.muted);
                }
            }
            "speed" => {
                if let Some(native) = &mut self.video.native {
                    native.set_cinema_rate(next_rate(
                        native.cinema_rate.or(self.nav.rate).unwrap_or(100),
                    ));
                }
            }

            "-" | "+" | "=" | "0" => {
                if let Some(native) = &mut self.video.native {
                    let scale = adjusted_scale(native.cinema_scale, key);
                    if scale != native.cinema_scale {
                        native.cinema_scale = scale;
                        native.apply_subtitle_scale(scale);
                        // mpv can cache the old subtitle overlay until the next frame.
                        if let Some(at) = self.prefs.paused {
                            self.native_seek(at, None);
                        }
                    }
                }
            }
            "exit" | "escape" => {
                self.leave_cinema(w, cx);
                return;
            }
            "space" | " " => {
                if let Some(at) = self.prefs.paused.take() {
                    self.seek_movie(if at >= duration { 0 } else { at })
                } else {
                    self.prefs.paused = Some(t);
                    self.seek_movie(t)
                }
            }
            "stop" => {
                self.prefs.paused = Some(0);
                self.seek_movie(0)
            }
            "left" => self.seek_movie(t.saturating_sub(10000)),
            "right" => self.seek_movie((t + 10000).min(duration.saturating_sub(1))),
            "home" => self.seek_movie(0),
            _ => return,
        }
        w.focus(&self.cinema_focus, cx);
        cx.notify()
    }
    pub fn cinema(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        use std::{cell::Cell, rc::Rc};
        let duration = self
            .streams
            .duration_ms
            .max(self.timeline.duration())
            .max(1);
        let t = self.movie_time().min(duration);
        let progress = t as f32 / duration as f32;
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let draw = bounds.clone();
        let point = move |x: Pixels| {
            let rect = bounds.get();
            target(
                f32::from(x - rect.left()),
                f32::from(rect.size.width),
                duration,
            )
        };
        let press = point.clone();
        let drag = point.clone();
        let slider = div()
            .id("film-slider")
            .min_w(px(100.))
            .test_support()
            .flex_1()
            .h(px(28.))
            .cursor_pointer()
            .relative()
            .flex()
            .items_center()
            .child(
                canvas(move |b, _, _| draw.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(
                div()
                    .w_full()
                    .h(px(6.))
                    .bg(rgb(0x465063))
                    .rounded_sm()
                    .child(div().h_full().w(relative(progress)).bg(rgb(0x46dfab))),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(progress))
                    .ml(px(-6.))
                    .size(px(12.))
                    .rounded_full()
                    .bg(rgb(0xffffff)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.prefs.scrub = Some(press(e.position.x));
                    cx.notify()
                }),
            );
        let native = self.video.native.as_ref().unwrap();
        let scale = native.cinema_scale;
        let rate = native.cinema_rate.or(self.nav.rate).unwrap_or(100);
        let mute_label = if native.muted {
            "cinema.unmute"
        } else {
            "cinema.mute"
        };
        let control = |id: &'static str, label: &'static str, tip: &'static str| {
            ui_button(id, cx)
                .label(tr(label))
                .tooltip(tr(tip))
                .on_click(cx.listener(move |this, _, w, cx| this.movie_action(id, w, cx)))
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x000000))
            .text_color(rgb(0xfafafa))
            .text_sm()
            .track_focus(&self.cinema_focus)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(self.video.native.as_ref().unwrap().surface()),
            )
            .when_some(native.draft.as_ref(), |d, draft| {
                d.child(self.fn_form(draft, cx))
            })
            .when(native.draft.is_none(), |d| {
                d.child(
                    bar()
                        .flex_wrap()
                        .px_3()
                        .py_2()
                        .bg(rgb(0x15181f))
                        .child(control(
                            "space",
                            if self.prefs.paused.is_some() {
                                "play_3"
                            } else {
                                "pause_2"
                            },
                            "space_pause_or_resume",
                        ))
                        .child(control(
                            "stop",
                            "■ Stop",
                            "stop_and_return_to_the_beginning",
                        ))
                        .child(
                            ui_button("speed", cx)
                                .label(format!("{}×", rate as f64 / 100.))
                                .tooltip(tr("playback_rate"))
                                .indicate(rate != 100, cx)
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.movie_action("speed", w, cx)),
                                ),
                        )
                        .child(control("mute", mute_label, mute_label).indicate(native.muted, cx))
                        .when(
                            self.prefs.paused.is_some() && !self.nav.mode.locked(),
                            |b| b.child(control("add-fn", "+ FN", "add_subtitle")),
                        )
                        .child(self.display_time(t))
                        .child(slider)
                        .child(self.display_time(duration))
                        .child(control("-", "A−", "cinema.smaller").disabled(scale == MIN_SCALE))
                        .child(
                            ui_button("cinema-reset-size", cx)
                                .label(format!("{scale}%"))
                                .w(px(60.))
                                .tooltip(tr("cinema.reset"))
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.movie_action("0", w, cx)),
                                ),
                        )
                        .child(control("+", "A+", "cinema.larger").disabled(scale == MAX_SCALE))
                        .child(control("exit", "back_esc", "return_to_the_subtitle_editor")),
                )
            })
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if this.prefs.scrub.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        this.prefs.scrub = Some(drag(e.position.x))
                    } else {
                        this.prefs.scrub = None
                    }
                    cx.notify()
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseUpEvent, w, cx| {
                    if this.prefs.scrub.is_some() {
                        this.seek_movie(point(e.position.x));
                        w.focus(&this.cinema_focus, cx);
                        cx.notify()
                    }
                }),
            )
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                if this
                    .video
                    .native
                    .as_ref()
                    .is_some_and(|n| n.draft.is_some())
                {
                    if e.keystroke.key == "escape" {
                        this.movie_action("cancel-fn", w, cx);
                        cx.stop_propagation();
                    }
                    return;
                }
                let code = keys::chord(&e.keystroke);
                let key = movie_key(
                    &e.keystroke.key,
                    &code,
                    this.hint("cinema"),
                    this.hint("stop"),
                );
                this.movie_action(key, w, cx);
                cx.stop_propagation()
            }))
    }
}
const MIN_SCALE: u16 = 10;
const MAX_SCALE: u16 = 300;

fn adjusted_scale(current: u16, key: &str) -> u16 {
    match key {
        "-" => current.saturating_sub(10).max(MIN_SCALE),
        "+" | "=" => (current + 10).min(MAX_SCALE),
        "0" => 100,
        _ => current,
    }
}

fn target(x: f32, width: f32, duration: u64) -> u64 {
    (((x as f64 / width.max(1.) as f64).clamp(0., 1.) * duration as f64).round() as u64)
        .min(duration.saturating_sub(1))
}
#[cfg(test)]
mod tests {
    #[test]
    fn fn_preserves_ass_dialogue_order() {
        let input = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,A,0,0,0,,First\nDialogue: 0,0:00:03.00,0:00:05.00,Default,B,0,0,0,,Last";
        let (doc, mut rows) = super::Ass::parse(input).unwrap();
        for start in [4000, 2500, 0] {
            let (index, cue) = super::fn_cue(
                &rows,
                Some(&doc),
                start,
                start + 1000,
                "Sign".into(),
                "FN".into(),
            );
            assert_eq!(cue.delivery(), super::Delivery::Both);
            rows.insert(index, cue);
        }
        let (_, read) = super::Ass::parse(&doc.encode(&rows)).unwrap();
        assert_eq!(
            read.iter().map(|r| r.2.as_str()).collect::<Vec<_>>(),
            ["Sign", "First", "Sign", "Last", "Sign"]
        );
        assert_eq!(read[4].3.as_ref().unwrap().actor, "FN");
    }
    #[test]
    fn fullscreen_escape_precedes_stop() {
        use super::movie_key;
        assert_eq!(movie_key("escape", "Escape", "F11", "Escape"), "exit");
        assert_eq!(movie_key("f11", "F11", "F11", "Escape"), "exit");
        assert_eq!(movie_key("s", "Ctrl+S", "F11", "Ctrl+S"), "stop");
        assert_eq!(movie_key("space", "Space", "F11", "Escape"), "space");
    }
    #[test]
    fn cinema_speed_cycle() {
        assert_eq!(
            [100, 200, 400, 800, 60].map(super::next_rate),
            [200, 400, 800, 100, 100]
        );
    }
    #[test]
    fn forced_narrative_duration() {
        use super::fn_end;
        assert_eq!(fn_end(1000, 2000, 5000, false), Some(3000));
        assert_eq!(fn_end(4000, 2000, 5000, true), Some(5000));
        assert_eq!(fn_end(4999, 2000, 5000, true), None);
        assert_eq!(fn_end(5000, 2000, 5000, false), None);
    }
    #[test]
    fn subtitle_size() {
        use super::adjusted_scale;
        assert_eq!(adjusted_scale(100, "-"), 90);
        assert_eq!(adjusted_scale(10, "-"), 10);
        assert_eq!(adjusted_scale(90, "+"), 100);
        assert_eq!(adjusted_scale(300, "="), 300);
        assert_eq!(adjusted_scale(30, "0"), 100);
    }
    #[test]
    fn player_seek() {
        assert_eq!(super::target(-30., 100., 2000), 0);
        assert_eq!(super::target(50., 100., 36036000), 18018000);
        assert_eq!(super::target(140., 100., 2000), 1999);
    }
}
