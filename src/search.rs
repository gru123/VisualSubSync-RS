use super::*;
use wave_track::Field;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::{checkbox::Checkbox, radio::Radio};
use std::ops::Range;

#[derive(Default)]
pub struct State {
    field: Field,
    favorite: Option<String>,
    values: [String; 2],
    history: [Vec<String>; 2],
    flags: [bool; 5],
    last: Option<(usize, Range<usize>, String)>,
    pub filtered: Option<Vec<usize>>,
    pub delivery: Option<bool>,
    status: String,
    panel: Option<Panel>,
    pub pos: Option<Point<Pixels>>,
    pub drag: Option<Point<Pixels>>,
    pub refresh: std::cell::Cell<bool>,
}
struct Panel {
    fields: [Entity<InputState>; 2],
    goto: Option<u64>,
    mode: usize,
    invalid: bool,
    origin: (usize, usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Operation {
    Preview,
    Find,
    Replace,
    ReplaceFind,
    All,
}

fn pattern(q: &str, [case, _, word, regex, _]: [bool; 5]) -> Result<regex::Regex, String> {
    if q.is_empty() {
        return Err(tr("invalid_value").into());
    }
    let mut p = if regex {
        q.to_owned()
    } else {
        regex::escape(q)
    };
    if word {
        p = format!(r"\b(?:{p})\b")
    }
    regex::RegexBuilder::new(&p)
        .case_insensitive(!case)
        .build()
        .map_err(|e| e.to_string())
}

impl State {
    fn remember(&mut self) {
        for (history, value) in self.history.iter_mut().zip(&self.values) {
            if !value.is_empty() {
                history.retain(|v| v != value);
                history.insert(0, value.clone());
                history.truncate(15);
            }
        }
    }
}

impl Editor {
    fn search_action(
        &mut self,
        op: Operation,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        use Operation::*;
        self.draft(cx)?;
        let track = wave_track::Track(self.nav.search.delivery);
        let state = &mut self.nav.search;
        if state.field == Field::Actor && !track.has_actors(&self.rows) {
            state.last = None;
            if op != Preview {
                return Err(tr("not_found").into());
            }
            state.field = Field::Text;
        }
        let field = state.field;
        let [query, replacement] = state.values.clone();
        let flags = state.flags;
        let re = pattern(&query, flags)?;
        if op != Preview {
            state.remember();
        }
        let previous = state.last.take().filter(|(i, _, original)| {
            *i == self.index && self.rows.get(*i).is_some_and(|r| field.value(r) == original)
        });
        let cursor = self.text.read(cx).selected_range();
        let mut start = if let Some((i, r, _)) = &previous {
            (*i, r.end + usize::from(r.is_empty()))
        } else if flags[1] {
            state
                .panel
                .as_ref()
                .map_or((self.index, cursor.start), |p| p.origin)
        } else {
            (0, 0)
        };
        if field == Field::Actor && previous.is_none() {
            start.1 = 0;
        }
        let mut count = 0;
        if !matches!(op, Find | Preview) {
            if self.nav.mode.timing() {
                return Err(tr("invalid_value").into());
            }
            let mut edits = Vec::new();
            for (i, row) in track.matches(&self.rows, &re, field) {
                if (op != All && i != self.index) || (op == All && flags[1] && i < self.index) {
                    continue;
                }
                let value = field.value(row);
                let mut out = String::new();
                let mut end = 0;
                for caps in re.captures_iter(value) {
                    let m = caps.get(0).unwrap();
                    if op != All && !previous.as_ref().is_some_and(|(_, r, _)| *r == m.range()) {
                        continue;
                    }
                    out.push_str(&value[end..m.start()]);
                    if flags[3] {
                        caps.expand(&replacement, &mut out)
                    } else {
                        out.push_str(&replacement)
                    }
                    end = m.end();
                    start = (i, out.len() + usize::from(m.is_empty()));
                    count += 1;
                }
                out.push_str(&value[end..]);
                if out != value {
                    if field == Field::Actor && (out.contains(['\r', '\n']) || (self.ass.is_some() && out.contains(','))) {
                        return Err(tr("actor_names_cannot_contain_commas_or_line_breaks").into());
                    }
                    if self.ass.is_none() && out.lines().any(|l| l.trim().is_empty()) {
                        return Err(tr("invalid_value").into());
                    }
                    edits.push((i, out));
                }
            }
            if !edits.is_empty() {
                self.checkpoint();
                for (i, text) in edits {
                    match field {
                        Field::Text => self.rows[i].2 = text,
                        Field::Actor => self.rows[i].ensure_actor().actor = text,
                    }
                }
                if field == Field::Actor { self.prepare_actors(); }
                self.load(w, cx);
                self.refresh_report(w, cx);
            }
        }
        let matches: Vec<_> = track.matches(&self.rows, &re, field).map(|(i, _)| i).collect();
        let total = matches.len();
        if matches!(op, Find | Preview | ReplaceFind) {
            let next = matches
                .iter()
                .copied()
                .filter(|&i| i >= start.0)
                .find_map(|i| {
                    re.find_iter(field.value(&self.rows[i]))
                        .find(|m| i != start.0 || m.start() >= start.1)
                        .map(|m| (i, m.range()))
                })
                .or_else(|| {
                    if flags[1] {
                        return None;
                    }
                    let i = *matches.first()?;
                    Some((i, re.find(field.value(&self.rows[i]))?.range()))
                });
            if let Some((i, r)) = next {
                if op != Preview || i != self.index {
                    self.run(Select(i), w, cx);
                } else {
                    self.scroll_row(i);
                }
                if field == Field::Actor {
                    self.actor.update(cx, |f, cx| f.set_selected_range(r.clone(), cx));
                } else {
                    self.text.update(cx, |f, cx| f.set_selected_range(r.clone(), cx));
                }
                self.nav.search.last = Some((i, r, field.value(&self.rows[i]).to_owned()));
            }
        }
        if flags[4] {
            self.selection
                .rows
                .retain(|i| matches.binary_search(i).is_ok());
            if let Ok(pos) = matches.binary_search(&self.index) {
                self.scroll.scroll_to_item(pos, ScrollStrategy::Nearest)
            }
            self.nav.search.filtered = Some(matches);
        }
        if op == All || op == Replace {
            return Ok(i18n::counted("count.replacements", count));
        }
        if self.nav.search.last.is_none() {
            return Err(tr("not_found").into());
        }
        Ok(format!(
            "#{} · {}: {total} · {}",
            self.index + 1,
            tr("matching_subtitles"),
            field.value(self.current())
        ))
    }
    pub fn again(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.nav.search.values[0].is_empty() {
            return self.open_find(w, cx);
        }
        self.message = self
            .search_action(Operation::Find, w, cx)
            .unwrap_or_else(|e| e);
        if self
            .nav
            .search
            .panel
            .as_ref()
            .is_none_or(|p| p.goto.is_some())
        {
            self.nav.search.filtered = None;
            self.refresh_filter();
        }
        cx.notify();
    }
    pub fn open_find(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.open_tool(None, w, cx)
    }
    pub fn open_goto(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.open_tool(
            Some(self.timeline.cursor.unwrap_or(self.current().0)),
            w,
            cx,
        )
    }
    fn open_tool(&mut self, goto: Option<u64>, w: &mut Window, cx: &mut Context<Self>) {
        let values = if let Some(t) = goto {
            [(self.index + 1).to_string(), self.display_time(t)]
        } else {
            self.nav.search.values.clone()
        };
        let mode = usize::from(goto.is_some() && self.rows.is_empty());
        let fields = values.map(|s| cx.new(|cx| InputState::new(w, cx).default_value(s)));
        if goto.is_none() {
            cx.observe(&fields[0], |this, input, cx| {
                if this
                    .nav
                    .search
                    .panel
                    .as_ref()
                    .is_some_and(|p| p.fields[0] == input)
                    && input.read(cx).value().to_string() != this.nav.search.values[0]
                {
                    cx.notify();
                }
            })
            .detach();
        }
        let origin = (self.index, self.text.read(cx).selected_range().start);
        fields[mode].update(cx, |f, cx| f.focus(w, cx));
        let state = &mut self.nav.search;
        state.panel = Some(Panel {
            fields,
            goto,
            mode,
            invalid: false,
            origin,
        });
        state.last = None;
        state.status.clear();
        state.drag = None;
        state.filtered = None;
        self.refresh_filter();
        cx.notify();
    }
    fn close_tool(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self
            .nav
            .search
            .panel
            .as_ref()
            .is_some_and(|p| p.goto.is_none())
        {
            self.nav.search.remember();
        }
        self.nav.search.panel = None;
        self.nav.search.drag = None;
        self.nav.search.filtered = None;
        self.refresh_filter();
        self.scroll_row(self.index);
        w.focus(&self.list_focus, cx);
        cx.notify();
    }
    pub fn tool_key(&mut self, key: &Keystroke, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(p) = &self.nav.search.panel else {
            return false;
        };
        if key.key == "escape" {
            self.close_tool(w, cx);
            cx.stop_propagation();
            return true;
        }
        if !p
            .fields
            .iter()
            .any(|f| f.read(cx).focus_handle(cx).is_focused(w))
        {
            return false;
        }
        if key.key == "enter" || key.key == "f3" {
            self.execute_tool(Operation::Find, w, cx);
            cx.stop_propagation();
        }
        true
    }
    fn execute_tool(&mut self, op: Operation, w: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.nav.search.panel.as_ref() else {
            return;
        };
        let values = panel
            .fields
            .each_ref()
            .map(|f| f.read(cx).value().to_string());
        if let Some(t) = panel.goto {
            if self.go(panel.mode, &values[panel.mode], t, w, cx) {
                self.close_tool(w, cx)
            } else if let Some(panel) = &mut self.nav.search.panel {
                panel.invalid = true;
            }
        } else {
            if op == Operation::Preview || values[0] != self.nav.search.values[0] {
                self.nav.search.last = None;
            }
            self.nav.search.values = values;
            self.nav.search.filtered = None;
            self.refresh_filter();
            if self.nav.search.values[0].is_empty() {
                self.nav.search.status.clear();
                self.nav.search.last = None;
                self.scroll_row(self.index);
            } else {
                self.nav.search.status = self.search_action(op, w, cx).unwrap_or_else(|e| e);
            }
        }
        cx.notify();
    }
    pub fn refresh_filter(&mut self) {
        let s = &mut self.nav.search;
        if s.field == Field::Actor && !wave_track::Track(s.delivery).has_actors(&self.rows) {
            s.field = Field::Text;
            s.last = None;
            s.filtered = None;
        }
        let text_filter = s.panel.as_ref().is_some_and(|p| p.goto.is_none())
            && s.flags[4]
            && !s.values[0].is_empty();
        if !text_filter && s.delivery.is_none() {
            s.filtered = None;
            return;
        }
        if !s.refresh.replace(false) && s.filtered.is_some() {
            return;
        }
        let re = text_filter.then(|| pattern(&s.values[0], s.flags));
        let ids: Vec<_> = wave_track::Track(s.delivery)
            .rows(&self.rows)
            .filter(|(_, r)| {
                re.as_ref()
                    .is_none_or(|result| result.as_ref().is_ok_and(|re| re.is_match(s.field.value(r))))
            })
            .map(|(i, _)| i)
            .collect();
        self.selection.rows.retain(|i| ids.binary_search(i).is_ok());
        s.filtered = Some(ids);
    }
    pub fn visible_range(&mut self, a: usize, b: usize) {
        self.selection
            .visible_range(a, b, self.nav.search.filtered.as_deref());
    }
    pub fn scroll_row(&self, i: usize) {
        let pos = match &self.nav.search.filtered {
            Some(ids) => ids.binary_search(&i).ok(),
            None => Some(i),
        };
        if let Some(pos) = pos {
            self.scroll.scroll_to_item(pos, ScrollStrategy::Nearest);
        }
    }
    pub fn floating_tool(&self, w: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = &self.nav.search;
        let panel = state.panel.as_ref()?;
        let fields = panel.fields.clone();
        let goto = panel.goto.is_some();
        let size = w.viewport_size();
        let width = px(if goto { 360. } else { 550. }).min(size.width);
        let pos = state
            .pos
            .unwrap_or(point((size.width - width) / 2., px(65.)));
        let pos = point(
            pos.x.clamp(px(0.), size.width - width),
            pos.y.clamp(
                px(0.),
                (size.height - px(if goto { 210. } else { 456. })).max(px(0.)),
            ),
        );
        let mut d = div()
            .absolute()
            .left(pos.x)
            .top(pos.y)
            .w(width)
            .occlude()
            .bg(cx.theme().background)
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .shadow_lg()
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .child(
                bar()
                    .child(
                        div()
                            .flex_1()
                            .cursor_pointer()
                            .text_center()
                            .child(tr(if goto { "goto" } else { "find" }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                    this.nav.search.drag = Some(e.position - pos);
                                    cx.notify();
                                    cx.stop_propagation();
                                }),
                            ),
                    )
                    .child(
                        ui_button("tool-x", cx)
                            .label("×")
                            .on_click(cx.listener(|this, _, w, cx| this.close_tool(w, cx))),
                    ),
            );
        if goto {
            for (i, label) in ["subtitle_number", "time"].into_iter().enumerate() {
                let f = fields[i].clone();
                d = d.child(
                    bar()
                        .child(
                            div().w(px(130.)).child(
                                Radio::new(("goto-kind", i))
                                    .label(tr(label))
                                    .checked(panel.mode == i)
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        if let Some(p) = &mut this.nav.search.panel {
                                            p.mode = i;
                                            p.invalid = false;
                                        }
                                        f.update(cx, |f, cx| f.focus(w, cx));
                                        cx.notify();
                                    })),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(Input::new(&fields[i]).disabled(panel.mode != i)),
                        ),
                );
            }
            if panel.invalid {
                d = d.child(tr("invalid_value"));
            }
        } else {
            // Run after rendering so selection can update the editor without re-entering it.
            if fields[0].read(cx).value().to_string() != state.values[0] {
                let view = cx.weak_entity();
                let input = fields[0].clone();
                w.defer(cx, move |w, cx| {
                    let _ = view.update(cx, |this, cx| {
                        if this
                            .nav
                            .search
                            .panel
                            .as_ref()
                            .is_some_and(|p| p.fields[0] == input)
                            && input.read(cx).value().to_string() != this.nav.search.values[0]
                        {
                            this.execute_tool(Operation::Preview, w, cx);
                        }
                    });
                });
            }
            let flags = state.flags;
            let history = &state.history;
            let timing = self.nav.mode.timing();
            let valid =
                state.last.as_ref().is_some_and(|(i, _, original)| {
                    *i == self.index && state.field.value(self.current()) == original
                }) && state.values[0] == fields[0].read(cx).value().to_string();
            let editor = cx.entity();
            for (i, label) in ["find", "replace_with"].into_iter().enumerate() {
                let field = fields[i].clone();
                let entries = history[i].clone();
                d = d.child(
                    bar()
                        .child(cell(tr(label), 110.))
                        .child(div().flex_1().child(Input::new(&field)))
                        .child(
                            controls::dropdown(("recent-search", i), String::new(), false, cx)
                                .accessibility_label(tr("history"))
                                .disabled(entries.is_empty())
                                .dropdown_menu(move |mut menu, _, _| {
                                    for s in entries.clone() {
                                        let field = field.clone();
                                        menu = menu.item(PopupMenuItem::new(s.clone()).on_click(
                                            move |_, w, cx| {
                                                field.update(cx, |f, cx| {
                                                    f.set_value(s.clone(), w, cx)
                                                })
                                            },
                                        ));
                                    }
                                    menu
                                }),
                        ),
                );
            }
            d = d.child(self.favorite_bar(cx));
            let mut options = div()
                .flex()
                .flex_col()
                .gap_2()
                .flex_1()
                .p_2()
                .border_1()
                .border_color(cx.theme().border)
                .rounded_md()
                .child(tr("options"));
            for (i, label) in [
                "case_sensitive",
                "from_cursor",
                "whole_words",
                "regular_expression",
                "matching_subtitles_only",
            ]
            .into_iter()
            .enumerate()
            {
                let view = editor.clone();
                options = options.child(
                    Checkbox::new(("search-option", i))
                        .label(tr(label))
                        .checked(flags[i])
                        .on_change(move |checked, w, cx| {
                            view.update(cx, |this, cx| {
                                this.nav.search.flags[i] = *checked;
                                this.execute_tool(Operation::Preview, w, cx);
                            });
                        }),
                );
            }
            let action = |id: &'static str, label: &'static str, op: Operation, disabled: bool| {
                ui_button(id, cx)
                    .w(px(130.))
                    .label(tr(label))
                    .disabled(disabled)
                    .on_click(cx.listener(move |this, _, w, cx| this.execute_tool(op, w, cx)))
            };
            let empty = fields[0].read(cx).value().is_empty();
            let buttons = div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    bar()
                        .child(action("tool-ok", "find", Operation::Find, empty))
                        .child(action(
                            "replace-find",
                            "replace_find",
                            Operation::ReplaceFind,
                            timing || !valid,
                        )),
                )
                .child(
                    bar()
                        .child(action(
                            "replace-one",
                            "replace",
                            Operation::Replace,
                            timing || !valid,
                        ))
                        .child(action(
                            "replace-all",
                            "replace_all",
                            Operation::All,
                            timing || empty,
                        )),
                )
                .child(div().h(px(32.)))
                .child(
                    bar().justify_end().child(
                        ui_button("tool-cancel", cx)
                            .w(px(130.))
                            .label(tr("close"))
                            .on_click(cx.listener(|this, _, w, cx| this.close_tool(w, cx))),
                    ),
                );
            let actors = wave_track::Track(state.delivery).has_actors(&self.rows);
            let mut columns = bar().gap_4();
            for (i, (field, label)) in [(Field::Text, "text"), (Field::Actor, "actor")].into_iter().enumerate() {
                columns = columns.child(
                    Radio::new(("find-column", i))
                        .label(tr(label))
                        .checked(state.field == field)
                        .disabled(field == Field::Actor && !actors)
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.nav.search.field = field;
                            this.execute_tool(Operation::Preview, w, cx);
                        })),
                );
            }
            return Some(
                d.child(bar().child(options).child(buttons))
                    .child(columns)
                    .child(div().text_xs().truncate().child(state.status.clone()))
                    .into_any_element(),
            );
        }
        Some(
            d.child(
                bar()
                    .justify_center()
                    .child(
                        ui_button("tool-ok", cx)
                            .label("OK")
                            .indicate(true, cx)
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.execute_tool(Operation::Find, w, cx)
                            })),
                    )
                    .child(
                        ui_button("tool-cancel", cx)
                            .label(tr("cancel"))
                            .on_click(cx.listener(|this, _, w, cx| this.close_tool(w, cx))),
                    ),
            )
            .into_any_element(),
        )
    }
    fn go(
        &mut self,
        mode: usize,
        raw: &str,
        t: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.draft(cx).is_err() {
            return false;
        }
        if mode == 0 {
            let Some(n) = raw
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=self.rows.len()).contains(n))
            else {
                return false;
            };
            if !wave_track::Track(self.nav.search.delivery).shows(&self.rows[n - 1]) {
                return false;
            }
            self.run(Select(n - 1), w, cx);
        } else {
            let Some(ms) = self.read_display(raw.trim(), t) else {
                return false;
            };
            if !self.rows.is_empty() {
                let track = wave_track::Track(self.nav.search.delivery);
                let target = track
                    .rows(&self.rows)
                    .find(|(_, r)| r.1 > ms)
                    .map(|(i, _)| i)
                    .or_else(|| track.previous(&self.rows, self.rows.len()));
                if let Some(i) = target {
                    self.run(Select(i), w, cx);
                }
            }
            self.timeline.cursor = Some(ms);
            self.timeline.seek(ms);
            self.video.edge = Some(ms);
            cx.notify();
        }
        true
    }
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Favorite {
    values: [String; 2],
    flags: [bool; 5],
}

impl Editor {
    fn favorite_dialog(&self, delete: bool, w: &mut Window, cx: &mut Context<Self>) {
        let state = &self.nav.search;
        let Some(panel) = &state.panel else { return };
        let values = panel
            .fields
            .each_ref()
            .map(|f| f.read(cx).value().to_string());
        let flags = state.flags;
        let current = state.favorite.clone().unwrap_or_default();
        let name = cx.new(|cx| InputState::new(w, cx).default_value(current.clone()));
        let editor = cx.entity();
        let error = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        w.open_dialog(cx, move |d, _, cx| {
            let mut d = d
                .centered()
                .w(px(440.))
                .title(commands::centered(tr("favorites")));
            if delete {
                d = d.child(commands::centered(format!(
                    "{} „{}”?",
                    tr("delete"),
                    current
                )));
            } else {
                d = d
                    .child(tr("search_name"))
                    .child(Input::new(&name))
                    .child(tr("using_an_existing_name_replaces_that_saved_search"));
            }
            if !error.borrow().is_empty() {
                d = d.child(
                    div()
                        .text_color(cx.theme().danger)
                        .child(error.borrow().clone()),
                );
            }
            let name = name.clone();
            let editor = editor.clone();
            let values = values.clone();
            let error = error.clone();
            d.footer(commands::footer(
                tr(if delete { "delete_2" } else { "save" }),
                Some(tr("cancel")),
                cx,
            ))
            .on_ok(move |_, w, cx| {
                let key = name.read(cx).value().trim().to_owned();
                let result = editor.update(cx, |this, cx| -> Result<(), String> {
                    if key.is_empty() {
                        return Err(tr("enter_a_search_name").into());
                    }
                    let before = this.prefs.favorites.clone();
                    if delete {
                        this.prefs.favorites.remove(&key);
                    } else {
                        pattern(&values[0], flags)?;
                        this.prefs.favorites.insert(
                            key.clone(),
                            Favorite {
                                values: values.clone(),
                                flags,
                            },
                        );
                    }
                    let previous = this.nav.search.favorite.clone();
                    this.nav.search.favorite = (!delete).then_some(key);
                    this.queue_settings(cx, move |editor| {
                        editor.prefs.favorites = before;
                        editor.nav.search.favorite = previous;
                    });
                    Ok(())
                });
                if let Err(message) = result {
                    error.replace(message);
                    w.refresh();
                    return false;
                }
                true
            })
        });
    }

    fn favorite_bar(&self, cx: &mut Context<Self>) -> Div {
        let names = self.prefs.favorites.keys().cloned().collect::<Vec<_>>();
        let current = self.nav.search.favorite.as_deref();
        let view = cx.weak_entity();
        bar()
            .child(cell(tr("favorites"), 110.))
            .child(
                controls::dropdown(
                    "favorites",
                    format!("★ {}", current.unwrap_or(tr("choose"))),
                    false,
                    cx,
                )
                .w(px(195.))
                .disabled(names.is_empty())
                .dropdown_menu(move |mut menu, _, _| {
                    for key in &names {
                        let key = key.clone();
                        let view = view.clone();
                        menu =
                            menu.item(PopupMenuItem::new(key.clone()).on_click(move |_, w, cx| {
                                let _ = view.update(cx, |this, cx| {
                                    let Some(fav) = this.prefs.favorites.get(&key).cloned() else {
                                        return;
                                    };
                                    let state = &mut this.nav.search;
                                    let Some(panel) =
                                        state.panel.as_ref().filter(|p| p.goto.is_none())
                                    else {
                                        return;
                                    };
                                    for (field, value) in panel.fields.iter().zip(fav.values) {
                                        field.update(cx, |f, cx| f.set_value(value, w, cx));
                                    }
                                    state.favorite = Some(key.clone());
                                    state.flags = fav.flags;
                                    this.execute_tool(Operation::Preview, w, cx);
                                });
                            }));
                    }
                    menu.scrollable(true).max_h(px(280.))
                }),
            )
            .child(
                ui_button("save-favorite", cx)
                    .label(tr("save_2"))
                    .on_click(cx.listener(|this, _, w, cx| this.favorite_dialog(false, w, cx))),
            )
            .child(
                ui_button("remove-favorite", cx)
                    .label(tr("delete_2"))
                    .disabled(current.is_none())
                    .on_click(cx.listener(|this, _, w, cx| this.favorite_dialog(true, w, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::pattern;
    #[test]
    fn favorite_round_trip() {
        let saved = super::Favorite {
            values: [r"(\w+), (\w+)".into(), "$2 $1".into()],
            flags: [true, false, false, true, true],
        };
        let json = serde_json::to_string(&saved).unwrap();
        let restored: super::Favorite = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.flags, saved.flags);
        assert_eq!(restored.values, saved.values);
        let re = pattern(&restored.values[0], restored.flags).unwrap();
        assert_eq!(
            re.replace("Kowalski, Jan", restored.values[1].as_str()),
            "Jan Kowalski"
        );
    }

    #[test]
    fn words_and_case() {
        let words = pattern("żółw", [false, false, true, false, false]).unwrap();
        assert!(words.is_match("Żółw!"));
        assert!(!words.is_match("żółwik"));
        assert!(
            !pattern("żółw", [true, false, true, false, false])
                .unwrap()
                .is_match("Żółw")
        );
        assert!(pattern("[", [true; 5]).is_err());
        assert!(pattern("[", [false; 5]).unwrap().is_match("["));
    }
}
