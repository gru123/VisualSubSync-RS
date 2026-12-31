use super::*;

impl Editor {
    pub(super) fn actor_names(&self) -> impl Iterator<Item = &str> {
        self.rows
            .iter()
            .filter_map(|row| row.3.as_ref().map(|e| e.actor.as_str()))
            .filter(|s| !s.trim().is_empty())
    }

    pub(super) fn prepare_actors(&self) {
        self.actor_slots.borrow_mut().fill(self.actor_names());
    }

    pub(super) fn available_actors(&self) -> std::collections::BTreeSet<String> {
        let slots = self.actor_slots.borrow();
        self.actor_names()
            .chain((1..=9).filter_map(|n| slots.get(n)))
            .map(str::to_owned)
            .collect()
    }

    fn finish_actor(&mut self, value: Option<String>, w: &mut Window, cx: &mut Context<Self>) {
        self.actor_candidates.take();
        if let Some(name) = value {
            self.actor
                .update(cx, |f, cx| f.set_value(name.clone(), w, cx));
            self.edit_actor(name, true, cx);
        }
        self.text.update(cx, |f, cx| f.focus(w, cx));
        cx.notify();
    }

    pub(super) fn actor_key(
        &mut self,
        key: &Keystroke,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.dialog || self.rows.is_empty() || self.nav.mode.timing() || self.drag.is_some() {
            return false;
        }
        let plain = key.modifiers == Modifiers::default();
        if self.actor_query.read(cx).focus_handle(cx).is_focused(w) && plain {
            match key.key.as_str() {
                "escape" => self.finish_actor(None, w, cx),
                "enter" => {
                    let query = self.actor_query.read(cx).value();
                    let name = if query.trim().is_empty() {
                        String::new()
                    } else {
                        actor_slots::matches(&self.actor_candidates.borrow(), &query)
                            .first()
                            .copied()
                            .unwrap_or(query.trim())
                            .to_owned()
                    };
                    if self.ass.is_some() && name.contains(',') {
                        self.message = tr("actor_names_cannot_contain_commas").into();
                        cx.notify();
                        return true;
                    }
                    self.finish_actor(Some(name), w, cx);
                }
                _ => return false,
            }
            return true;
        }
        let digit = (key.modifiers
            == Modifiers {
                alt: true,
                ..Default::default()
            })
        .then(|| key.key.parse::<usize>().ok())
        .flatten()
        .filter(|n| (1..=9).contains(n));
        if !(plain && key.key == "f9") && digit.is_none() {
            return false;
        }
        if !self.list_focus.is_focused(w)
            && !self.text.read(cx).focus_handle(cx).is_focused(w)
            && !self.actor.read(cx).focus_handle(cx).is_focused(w)
        {
            return false;
        }
        let code = keys::chord(key);
        if keys::ACTIONS.iter().any(|a| self.hint(a.0) == code) {
            return false;
        }
        self.prepare_actors();
        if let Some(n) = digit {
            let name = self.actor_slots.borrow().get(n).map(str::to_owned);
            let Some(name) = name else { return false };
            self.actor
                .update(cx, |f, cx| f.set_value(name.clone(), w, cx));
            self.edit_actor(name, true, cx);
            cx.notify();
        } else {
            let names = self.available_actors();
            self.actor_candidates.replace(names.into_iter().collect());
            let name = self.actor.read(cx).value().to_string();
            self.actor_query.update(cx, |f, cx| {
                f.set_value(name, w, cx);
                f.focus(w, cx);
                f.select_all(w, cx);
            });
            cx.notify();
        }
        true
    }

    pub(super) fn actor_picker(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let searching = self.actor_query.read(cx).focus_handle(cx).is_focused(w);
        let field = if searching {
            &self.actor_query
        } else {
            &self.actor
        };
        let input = Input::new(field)
            .disabled(self.nav.mode.timing() || self.rows.is_empty())
            .id("actor")
            .aria_label(tr("actor"))
            .suffix(self.actor_menu(cx));
        let mut picker = div().relative().w(px(192.)).min_w(px(95.)).child(input);
        if searching {
            let query = field.read(cx).value();
            let names = self.actor_candidates.borrow();
            let choices = actor_slots::matches(&names, &query);
            if !choices.is_empty() {
                let mut list = div()
                    .flex()
                    .flex_col()
                    .w(px(220.))
                    .rounded_md()
                    .shadow_lg()
                    .p_1()
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border);
                for (i, name) in choices.into_iter().enumerate() {
                    let title = self.actor_slots.borrow().label(name);
                    let value = name.to_owned();
                    list = list.child(
                        div()
                            .id(("actor-match", i))
                            .px_2()
                            .py_1()
                            .truncate()
                            .cursor_pointer()
                            .when(i == 0 && !query.trim().is_empty(), |d| {
                                d.bg(cx.theme().secondary)
                            })
                            .hover(|d| d.bg(cx.theme().secondary))
                            .child(title)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, w, cx| {
                                    w.prevent_default();
                                    this.finish_actor(Some(value.clone()), w, cx);
                                    cx.stop_propagation();
                                }),
                            ),
                    );
                }
                picker = picker.child(
                    deferred(div().absolute().left_0().top(px(32.)).child(list)).with_priority(2),
                );
            }
        }
        picker
    }
}
