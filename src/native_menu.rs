// Adapt the same command tree and callbacks used by the in-window menus.
use super::*;
use gpui_kit::component::{
    input,
    menu::{PopupMenu, PopupMenuItem},
};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
#[derive(Clone, PartialEq, Eq, Hash, Debug, gpui_kit::Action)]
#[action(no_json, no_register)]
pub(super) enum Invoke {
    Item(usize),
    Key(String),
}

#[derive(Default)]
pub(super) struct State {
    signature: Option<u64>,
    bound: std::collections::HashSet<String>,
    pub callbacks: Rc<HashMap<Invoke, Handler>>,
}

fn equivalent(binding: &str) -> String {
    match binding {
        "Ctrl+Q" | "Ctrl+H" | "Ctrl+W" | "Ctrl+," => {
            binding.to_ascii_lowercase().replace("ctrl+", "ctrl-")
        }
        "Ctrl+Y" => "cmd-shift-z".into(),
        "Escape" | "" => String::new(),
        _ => binding
            .to_ascii_lowercase()
            .replace("ctrl+", "cmd-")
            .replace("alt+", "alt-")
            .replace("shift+", "shift-"),
    }
}

#[derive(Default)]
struct Builder {
    handlers: HashMap<Invoke, Handler>,
}
impl Builder {
    fn item(
        &mut self,
        label: SharedString,
        key: String,
        handler: Handler,
        disabled: bool,
        checked: bool,
    ) -> MenuItem {
        // AppKit validates actions by type. Disabled rows must have no listener.
        if disabled {
            return MenuItem::action(label, NoAction)
                .disabled(true)
                .checked(checked);
        }
        let action = if key.is_empty() || self.handlers.contains_key(&Invoke::Key(key.clone())) {
            Invoke::Item(self.handlers.len())
        } else {
            Invoke::Key(key)
        };
        self.handlers.insert(action.clone(), handler);
        MenuItem::action(label, action).checked(checked)
    }

    fn items(
        &mut self,
        model: &PopupMenu,
        top: Option<usize>,
        editor: &Editor,
        cx: &App,
    ) -> Vec<MenuItem> {
        let mut out = Vec::new();
        for (index, row) in model.entries().iter().enumerate() {
            let (label, handler, disabled, checked) = match row {
                PopupMenuItem::Separator => {
                    if !out.is_empty() && !matches!(out.last(), Some(MenuItem::Separator)) {
                        out.push(MenuItem::separator());
                    }
                    continue;
                }
                PopupMenuItem::Submenu {
                    label,
                    menu,
                    disabled,
                    ..
                } => {
                    let children = self.items(menu.read(cx), None, editor, cx);
                    out.push(MenuItem::submenu(
                        Menu::new(label.clone()).disabled(*disabled).items(children),
                    ));
                    continue;
                }
                PopupMenuItem::Item {
                    label,
                    handler: Some(handler),
                    disabled,
                    checked,
                    ..
                }
                | PopupMenuItem::ElementItem {
                    accessibility_label: Some(label),
                    handler: Some(handler),
                    disabled,
                    checked,
                    ..
                } => (label, handler, *disabled, *checked),
                _ => continue,
            };
            if top == Some(5) && label.as_ref() == tr("preferences") {
                continue;
            }
            // Top-level command definitions and popup rows share the same order,
            // including separators. Settings and nested items use their own handlers.
            let id = top
                .and_then(|i| navigation::MENUS[i].get(index))
                .map(|&(id, _)| id);
            if matches!(id, Some("about" | "exit")) {
                continue;
            }
            let key = match id {
                Some("close") if editor.hint("close").is_empty() => "cmd-w".into(),
                Some(id) => equivalent(editor.hint(id)),
                None => String::new(),
            };
            if let Some("undo" | "redo") = id {
                let action = if id == Some("undo") {
                    OsAction::Undo
                } else {
                    OsAction::Redo
                };
                if matches!(key.as_str(), "cmd-z" | "cmd-shift-z") {
                    out.push(if id == Some("undo") {
                        MenuItem::os_action(label.clone(), input::Undo, action)
                    } else {
                        MenuItem::os_action(label.clone(), input::Redo, action)
                    });
                    continue;
                }
            }
            out.push(self.item(label.clone(), key, handler.clone(), disabled, checked));
        }
        if matches!(out.last(), Some(MenuItem::Separator)) {
            out.pop();
        }
        out
    }
}

impl Editor {
    pub(super) fn sync_native_menu(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Reinstall only when a visible value changes, never on every playback frame.
        let p = &self.prefs;
        let mut hash = DefaultHasher::new();
        for &(id, _) in navigation::MENUS.iter().flat_map(|m| m.iter()) {
            self.menu_flags(id).hash(&mut hash);
        }
        for track in &self.streams.subtitles {
            (&track.label, &track.codec).hash(&mut hash);
        }
        (
            &p.recent,
            &p.source,
            &p.last,
            &self.media,
            self.streams.fps.map(|fps| fps.ratio()),
            self.nav.rate,
            self.nav.mode as u8,
        )
            .hash(&mut hash);
        (
            p.frames,
            p.alternating,
            p.order,
            p.minutes,
            p.backup,
            p.on_play,
            p.ignore,
            p.dictionary.code,
            p.check_square,
            p.spell,
            p.symspell,
        )
            .hash(&mut hash);
        (
            p.language,
            &p.fonts,
            p.sizes,
            &p.shortcuts,
        )
            .hash(&mut hash);
        let signature = Some(hash.finish());
        if self.nav.native.signature == signature {
            return;
        }
        let mut b = Builder::default();
        let command = |id: &'static str| -> Handler {
            let view = cx.weak_entity();
            Rc::new(move |_, w, cx| {
                let _ = view.update(cx, |this, cx| {
                    if id == "preferences" {
                        this.preferences_panel(w, cx)
                    } else {
                        this.command(id, w, cx)
                    }
                });
            })
        };
        let app = Menu::new("VisualSubSync RS").items([
            b.item(
                tr("about").into(),
                String::new(),
                command("about"),
                false,
                false,
            ),
            MenuItem::separator(),
            b.item(
                format!("{}…", tr("preferences")).into(),
                "cmd-,".into(),
                command("preferences"),
                false,
                false,
            ),
            MenuItem::separator(),
            MenuItem::os_submenu(tr("services"), SystemMenuType::Services),
            MenuItem::separator(),
            b.item(
                tr("hide_visualsubsync_rs").into(),
                "cmd-h".into(),
                Rc::new(|_, _, cx| cx.hide()),
                false,
                false,
            ),
            b.item(
                tr("hide_others").into(),
                "cmd-alt-h".into(),
                Rc::new(|_, _, cx| cx.hide_other_apps()),
                false,
                false,
            ),
            b.item(
                tr("show_all").into(),
                String::new(),
                Rc::new(|_, _, cx| cx.unhide_other_apps()),
                false,
                false,
            ),
            MenuItem::separator(),
            b.item(
                tr("quit_visualsubsync_rs").into(),
                "cmd-q".into(),
                command("exit"),
                false,
                false,
            ),
        ]);
        let mut menus = vec![app];
        for (i, &header) in navigation::HEADERS.iter().enumerate() {
            let model = self.menu_model(i, w, cx);
            let mut items = b.items(model.read(cx), Some(i), self, cx);
            if i == 1 {
                items.extend([
                    MenuItem::separator(),
                    MenuItem::os_action(tr("cut"), input::Cut, OsAction::Cut),
                    MenuItem::os_action(tr("copy"), input::Copy, OsAction::Copy),
                    MenuItem::os_action(tr("paste"), input::Paste, OsAction::Paste),
                    MenuItem::os_action(
                        tr("select_all"),
                        input::SelectAll,
                        OsAction::SelectAll,
                    ),
                ]);
            }
            if !items.is_empty() {
                menus.push(Menu::new(tr(header)).items(items));
            }
        }
        for action in b.handlers.keys() {
            if let Invoke::Key(key) = action
                && self.nav.native.bound.insert(key.clone())
                && let Ok(binding) = KeyBinding::load(
                    key,
                    Box::new(action.clone()),
                    Some(std::rc::Rc::new(
                        KeyBindingContextPredicate::parse("VssEditor").unwrap(),
                    )),
                    false,
                    None,
                    cx,
                )
            {
                cx.bind_keys([binding]);
            }
        }
        self.nav.native.signature = signature;
        self.nav.native.callbacks = Rc::new(b.handlers);
        cx.set_menus(menus);
    }
}

#[cfg(test)]
mod tests {
    use super::{Builder, Handler, Keystroke, MenuItem, Rc, equivalent};
    #[test]
    fn mac_key_equivalents() {
        for (binding, mac) in [
            ("Ctrl+S", "cmd-s"),
            ("Ctrl+Q", "ctrl-q"),
            ("Ctrl+,", "ctrl-,"),
            ("Ctrl+Y", "cmd-shift-z"),
            ("Ctrl+Shift+K", "cmd-shift-k"),
            ("F3", "f3"),
            ("Alt+A", "alt-a"),
            ("Escape", ""),
        ] {
            assert_eq!(equivalent(binding), mac);
        }
        for key in ["cmd-,", "cmd-q", "cmd-h", "cmd-alt-h", "cmd-shift-z"] {
            assert!(Keystroke::parse(key).is_ok(), "{key}");
        }
    }

    #[test]
    fn unavailable_items_have_no_handlers() {
        let mut b = Builder::default();
        let cb: Handler = Rc::new(|_, _, _| {});
        let item = b.item("Disabled".into(), "cmd-s".into(), cb.clone(), true, false);
        assert!(matches!(item, MenuItem::Action { disabled: true, .. }));
        assert!(b.handlers.is_empty());
        let item = b.item("Loop".into(), String::new(), cb, false, true);
        assert!(matches!(item, MenuItem::Action { checked: true, .. }));
        assert_eq!(b.handlers.len(), 1);
    }
}
