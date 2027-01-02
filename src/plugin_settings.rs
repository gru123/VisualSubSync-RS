use super::*;
use gpui_kit::base::Radio;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::color_picker::{ColorPicker, ColorPickerState};
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub sort: usize,
    pub languages: plugin_rules::Overrides,
    pub colors: BTreeMap<String, u32>,
    pub params: BTreeMap<String, BTreeMap<String, Value>>,
    pub alt: bool,
    pub hide_scenes: bool,
    pub rs23: bool,
    pub rs_level: usize,
    pub preset: String,
    saved: BTreeMap<String, Profile>,
}
// Keep the original RS 23 flag for saved VSS 2 / Enhanced settings.
const TARGETS: [(usize, u32); 5] = [(0, 2000), (0, 2300), (1, 2695), (2, 3095), (3, 3495)];

impl Options {
    pub fn rs_choice(&self) -> usize {
        if self.rs23 {
            1
        } else if (1..=3).contains(&self.rs_level) {
            self.rs_level + 1
        } else {
            0
        }
    }
    pub fn rs_target(&self) -> (usize, u32) {
        TARGETS[self.rs_choice()]
    }
    pub fn set_rs(&mut self, choice: usize) {
        self.rs23 = choice == 1;
        self.rs_level = TARGETS[choice].0;
    }
}

pub fn rs_label(i: usize) -> String {
    if i == 1 {
        return "RS 23 · VSS 2 / Enhanced".into();
    }
    let (level, value) = TARGETS[i];
    let label = tr(["perfect", "good", "a_bit_fast", "fast_acceptable"][level]);
    format!(
        "{} · RS {}",
        label.trim_end_matches(['.', '。']),
        value as f64 / 100.
    )
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shortcuts: Option<BTreeMap<String, String>>,
    #[serde(default)]
    frames: [bool; 3],
    #[serde(default)]
    target: Option<usize>,
    #[serde(default)]
    mouse: Option<([usize; 3], bool)>,
    dictionary: String,
    pub timing: [u64; 4],
    pub offsets: [u64; 3],
    show: bool,
    rs23: bool,
    active: BTreeMap<String, bool>,
    params: plugin_params::Params,
}

pub fn profiles() -> &'static BTreeMap<String, Profile> {
    static DATA: std::sync::OnceLock<BTreeMap<String, Profile>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("subtitle_profiles.json")).expect("subtitle profiles")
    })
}

impl Draft {
    pub fn apply_profile(&self, profile: &Profile) {
        let mut opts = self.options.borrow_mut();
        let mut active = self.active.borrow_mut();
        if let Some(dict) = spelling::find(&profile.dictionary) {
            self.dictionary.set(Some(dict));
            self.lang.set(plugin_rules::language(dict.code));
        }
        // User presets capture the entire plugin selection and all overrides.
        // Built-in templates only change the keys present in the source profile.
        if profile.target.is_some() {
            active.clear();
            opts.params.clear();
        }
        for (file, enabled) in &profile.active {
            if *enabled {
                active.insert(file.clone());
            } else {
                active.remove(file);
            }
        }
        for (name, values) in &profile.params {
            opts.params
                .entry(name.clone())
                .or_default()
                .extend(values.clone());
        }
        opts.hide_scenes = !profile.show;
        if profile.rs23 {
            opts.set_rs(1);
        }
        self.applied.set(true);
    }
}

type Shared<T> = Rc<RefCell<T>>;
#[derive(Clone, Default)]
pub struct Draft {
    scanning: Rc<Cell<bool>>,
    names: Shared<Vec<(String, String)>>,
    local_files: Shared<BTreeSet<String>>,
    pub active: Shared<BTreeSet<String>>,
    lang: Rc<Cell<&'static str>>,
    pub dictionary: Rc<Cell<Option<spelling::Dictionary>>>,
    base_params: Rc<Value>,
    metadata_input: Rc<String>,
    pending: Shared<BTreeSet<String>>,
    pub options: Shared<Options>,
    pub applied: Rc<Cell<bool>>,
    metadata: Shared<BTreeMap<String, Value>>,
    selected: Rc<Cell<usize>>,
    scroll: [ScrollHandle; 2],
    reveal: Rc<Cell<bool>>,
}
fn dot_radio(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    cx: &App,
) -> Radio {
    let label = label.into();
    let blue = controls::palette(true, cx).fg;
    let ring = if selected {
        blue
    } else {
        cx.theme().muted_foreground
    };
    Radio::new(id)
        .checked(selected)
        .accessibility_label(label.clone())
        .flex()
        .items_center()
        .gap_2()
        .py_0p5()
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .rounded_full()
                .border_1()
                .border_color(ring)
                .flex()
                .items_center()
                .justify_center()
                .when(selected, |d| {
                    d.child(div().size(px(8.)).rounded_full().bg(blue))
                }),
        )
        .child(div().flex_1().min_w_0().whitespace_normal().child(label))
}
const BEHAVIOR: [&str; 3] = ["Spirit", "VSS 2", "Enhanced"];

fn preset_name(key: &str) -> String {
    if key.is_empty() {
        tr("none").into()
    } else {
        key.replace('_', " ")
    }
}

fn preset_keys(netflix: bool) -> impl Iterator<Item = &'static str> {
    std::iter::once("").chain(BEHAVIOR).chain(
        profiles()
            .keys()
            .filter(move |_| !netflix)
            .map(String::as_str),
    )
}

fn reserved_name<'a>(label: &str, mut saved: impl Iterator<Item = &'a str>) -> bool {
    let normalized = label.replace('_', " ").to_lowercase();
    let matches = |key: &str| key.replace('_', " ").to_lowercase() == normalized;
    preset_keys(false).any(matches) || saved.any(matches)
}

fn speed(mode: usize) -> [(&'static str, i32); 6] {
    let spirit = mode == 0;
    [
        ("ParamMode", if spirit { 1 } else { 3 }),
        ("ParamMaxCps", if spirit { 25 } else { 30 }),
        ("ParamOptimize", (!spirit) as i32),
        ("ParamBreakSceneChanges", (!spirit) as i32),
        ("ParamIgnoreLinesOf", if spirit { 0 } else { 3 }),
        ("ParamMaxStartMove", if mode == 2 { 200 } else { 0 }),
    ]
}
fn display(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
}
impl Draft {
    pub(super) fn refresh_script(&self, key: &str, info: Value, local: bool) {
        if local {
            self.local_files.borrow_mut().insert(key.to_owned());
        } else {
            self.local_files.borrow_mut().remove(key);
        }
        let mut names = self.names.borrow_mut();
        if key.starts_with("user/") && !names.iter().any(|(k, _)| k == key) {
            self.selected.set(names.len());
            names.push((key.to_owned(), key[5..].to_owned()));
            self.reveal.set(true);
        }
        self.metadata.borrow_mut().insert(key.to_owned(), info);
    }
    pub fn new(editor: &Editor, w: &mut Window, cx: &mut Context<Editor>) -> Self {
        let data = editor.raw_plugin_input(&[], cx);
        let draft = Self {
            scanning: Rc::new(Cell::new(true)),
            active: Rc::new(RefCell::new(editor.prefs.plugins.clone())),
            dictionary: Rc::new(Cell::new(Some(editor.prefs.dictionary))),
            lang: Rc::new(Cell::new(plugin_rules::language(
                editor.prefs.dictionary.code,
            ))),
            base_params: Rc::new(data["params"].clone()),
            metadata_input: Rc::new(plugin_rules::compact(&data)),
            ..Self::default()
        };
        draft.options.replace(editor.prefs.js.clone());

        let input = draft.metadata_input.as_ref().clone();
        let meta = draft.metadata.clone();
        let active = editor.prefs.plugins.clone();
        let names = draft.names.clone();
        let local_files = draft.local_files.clone();
        let scanning = draft.scanning.clone();
        let scan = cx.background_executor().spawn(async move {
            let (mut sources, local) = plugins::scripts();
            let labels = plugins::labels(&sources);
            sources.retain(|file, _| !file.starts_with("user/") || active.contains(file));
            (labels, local, sources)
        });
        cx.spawn_in(w, async move |_, cx| {
            let (labels, local, sources) = scan.await;
            names.replace(labels);
            local_files.replace(local);
            scanning.set(false);
            let Ok(task) = cx.update(|w, cx| {
                w.refresh();
                cx.background_executor().spawn(async move {
                    sources
                        .into_iter()
                        .map(|(key, src)| {
                            let info = plugin_rules::metadata(&input, &src, plugins::measure);
                            (key, info)
                        })
                        .collect::<BTreeMap<_, _>>()
                })
            }) else {
                return;
            };
            let result = task.await;
            let _ = cx.update(|w, _| {
                for (key, value) in result {
                    meta.borrow_mut().entry(key).or_insert(value);
                }
                w.refresh()
            });
        })
        .detach();
        draft
    }
    // Do not evaluate a disabled user script just because Preferences opened.
    fn inspect(&self, key: String, enable: bool, w: &mut Window, cx: &mut App) {
        if !self.pending.borrow_mut().insert(key.clone()) {
            return;
        }
        let draft = self.clone();
        let file = speakers::home()
            .join("jsplugin")
            .join(key.trim_start_matches("user/"));
        let input = self.metadata_input.as_ref().clone();
        let work = cx.background_executor().spawn(async move {
            match script_file::read(&file) {
                Ok(Some(src)) => plugin_rules::metadata(&input, &src, plugins::measure),
                _ => json!({"error":true,"description":"JS • UTF-8, < 1 MiB"}),
            }
        });
        w.spawn(cx, async move |cx| {
            let info = work.await;
            let _ = cx.update(|w, cx| {
                draft.pending.borrow_mut().remove(&key);
                draft
                    .metadata
                    .borrow_mut()
                    .entry(key.clone())
                    .or_insert(info);
                w.refresh();
                if !enable {
                    draft.languages(&key, w, cx);
                    return;
                }
                let meta = draft.metadata.borrow();
                let info = &meta[&key];
                if info["error"] == true
                    || !plugin_rules::allowed(
                        &key,
                        draft.lang.get(),
                        info,
                        &draft.options.borrow().languages,
                    )
                {
                    return;
                }
                let others = plugin_rules::clashes(&meta, &draft.effective(), &key);
                if others.is_empty() {
                    draft.active.borrow_mut().insert(key);
                } else {
                    confirm_plugin(key, others, draft.active.clone(), w, cx);
                }
            });
        })
        .detach();
    }

    pub fn ready(
        &self,
        profile: Option<&plugin_rules::Profile>,
        w: &mut Window,
        cx: &mut App,
    ) -> bool {
        if !self.pending.borrow().is_empty() {
            return false;
        }
        let files = profile.map_or_else(
            || self.active.borrow().clone(),
            |p| p.select(&self.active.borrow()),
        );
        let effective = plugin_rules::effective(
            &self.metadata.borrow(),
            &files,
            self.lang.get(),
            &self.options.borrow().languages,
        );
        if let Some((a, b)) = plugin_rules::conflict(&self.metadata.borrow(), &effective) {
            let active = self.active.clone();
            w.open_dialog(cx, move |d, _, cx| {
                let mut row = bar().gap_2();
                for (i, (keep, remove)) in [(&a, &b), (&b, &a)].into_iter().enumerate() {
                    let active = active.clone();
                    let remove = remove.clone();
                    row = row.child(
                        ui_button(("keep-plugin", i), cx)
                            .primary()
                            .label(keep.clone())
                            .on_click(move |_, w, cx| {
                                active.borrow_mut().remove(&remove);
                                w.close_dialog(cx);
                                w.refresh();
                            }),
                    );
                }
                d.centered()
                    .title(tr("plugin_conflict"))
                    .child(tr("choose_the_plugin_to_keep_enabled"))
                    .child(row)
            });
            return false;
        }
        true
    }

    pub fn effective(&self) -> BTreeSet<String> {
        plugin_rules::effective(
            &self.metadata.borrow(),
            &self.active.borrow(),
            self.lang.get(),
            &self.options.borrow().languages,
        )
    }
    pub fn search_input(&self, w: &mut Window, cx: &mut App) -> Entity<InputState> {
        let search = cx.new(|cx| InputState::new(w, cx).placeholder(tr("search_plugins")));
        let reveal = self.reveal.clone();
        w.subscribe(
            &search,
            cx,
            move |_, e: &gpui_kit::component::input::InputEvent, w, _| {
                if matches!(e, gpui_kit::component::input::InputEvent::Change) {
                    reveal.set(true);
                    w.refresh();
                }
            },
        )
        .detach();
        search
    }

    pub fn sorting(&self, cx: &App) -> Div {
        let sort = self.options.borrow().sort;
        bar().flex_wrap().child(tr("sort_errors_by")).children(
            ["color", "time", "plugin", "message"]
                .into_iter()
                .enumerate()
                .map(|(i, label)| {
                    let options = self.options.clone();
                    ui_button(("error-sort", i), cx)
                        .label(tr(label))
                        .indicate(sort == i, cx)
                        .on_click(move |_, w, _| {
                            options.borrow_mut().sort = i;
                            w.refresh()
                        })
                }),
        )
    }

    pub fn render(
        &self,
        owner: WeakEntity<Editor>,
        search: &Entity<InputState>,
        profile: Option<&plugin_rules::Profile>,
        cx: &mut App,
    ) -> Div {
        let catalog = self.names.borrow();
        let names = catalog.as_slice();
        if self.scanning.get() {
            return div().child(tr("loading_plugins"));
        }
        if names.is_empty() {
            let settings = self.clone();
            let path = std::env::current_exe()
                .map(|p| p.with_file_name("jsplugin"))
                .unwrap_or_else(|_| "jsplugin".into());
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .child(format!("{} • {}", tr("not_found"), path.display()))
                .child(
                    ui_button("new-js", cx)
                        .label(tr("js.new"))
                        .on_click(move |_, w, cx| {
                            js_editor::new_script(owner.clone(), settings.clone(), w, cx)
                        }),
                );
        }
        let scroll = |body: AnyElement, i: usize| {
            controls::scroll_column(body, &self.scroll[i])
                .flex_1()
                .min_h_0()
        };
        let meta = self.metadata.borrow();
        let opts = self.options.borrow();
        let files = profile.map_or_else(
            || self.active.borrow().clone(),
            |p| p.select(&self.active.borrow()),
        );
        let eligible = plugin_rules::eligible(&meta, &files, self.lang.get(), &opts.languages);
        let effective = plugin_rules::effective(&meta, &files, self.lang.get(), &opts.languages);
        let query = search.read(cx).value();
        let title = |i: usize| {
            let (key, fallback) = &names[i];
            meta.get(key)
                .and_then(|v| v["name"].as_str())
                .unwrap_or(fallback)
                .to_owned()
        };
        let (visible, current) =
            plugin_rules::filter_plugins(names, &meta, &query, self.selected.get());
        if self.reveal.replace(false) {
            self.scroll[0].set_offset(Default::default());
            if let Some(index) = visible.iter().position(|&i| Some(i) == current) {
                self.scroll[0].scroll_to_item(index);
            }
        }
        if let Some(i) = current
            && self.selected.replace(i) != i
        {
            self.scroll[1].set_offset(Default::default());
        }
        let color_of = |i: usize| {
            opts.colors.get(&title(i)).copied().unwrap_or_else(|| {
                meta.get(&names[i].0)
                    .and_then(|v| v["color"].as_u64())
                    .unwrap_or(0x659cd7) as u32
            }) & 0xffffff
        };
        let scope = |key: &str| {
            if !meta.contains_key(key) && !opts.languages.contains_key(key) {
                return tr("not_loaded").to_owned();
            }
            plugin_rules::restrictions(
                meta.get(key).unwrap_or(&Value::Null),
                opts.languages.get(key),
                tr("all_languages"),
                tr("except_2"),
                tr("no_languages"),
            )
        };
        let reason = |key: &str| {
            if let Some(p) = profile.filter(|p| p.replaces(key)) {
                return Some(format!("{} · {}", tr("inactive"), tr(p.label)));
            }
            if !plugin_rules::allowed(
                key,
                self.lang.get(),
                meta.get(key).unwrap_or(&Value::Null),
                &opts.languages,
            ) {
                Some(format!(
                    "{} ({}) · {}",
                    tr("inactive"),
                    self.lang.get(),
                    scope(key)
                ))
            } else {
                plugin_rules::blocked(key, &eligible).map(|r| tr(r).to_owned())
            }
        };
        let display_names = |files: &[String]| {
            files
                .iter()
                .map(|f| {
                    names
                        .iter()
                        .position(|(key, _)| key == f)
                        .map(&title)
                        .unwrap_or_else(|| f.clone())
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let amber = rgb(if cx.theme().mode.is_dark() {
            0xffc15c
        } else {
            0x914500
        });
        let selected_bg = controls::palette(true, cx).hover;
        let mut list = div()
            .id("js-options")
            .overflow_y_scroll()
            .track_scroll(&self.scroll[0])
            .h_full()
            .flex()
            .flex_col();
        let local_files = self.local_files.borrow();
        let hover = controls::overlay(cx, 0.08);
        for i in visible {
            let key = &names[i].0;
            let active = self.active.clone();
            let lazy = key.starts_with("user/") && !meta.contains_key(key);
            let ready = (meta.contains_key(key) || lazy) && !self.pending.borrow().contains(key);
            let draft = self.clone();
            let why = reason(key);
            let blocked = why.is_some();
            let conflicts = plugin_rules::clashes(&meta, &effective, key);
            let warning = !blocked && !conflicts.is_empty();
            let conflict_tip = warning
                .then(|| format!("{} · {}", tr("conflicts_with"), display_names(&conflicts)));
            let key = key.clone();
            let checked = files.contains(&key);
            let selected = self.selected.clone();
            let handles = self.scroll.clone();
            let select = selected.clone();
            let check_scroll = handles.clone();
            let toggle = Checkbox::new(("plugin", i))
                .checked(checked)
                .disabled(blocked || !ready)
                .on_change(move |on, w, cx| {
                    if blocked || !ready {
                        return;
                    }
                    check_scroll[1].set_offset(Default::default());

                    select.set(i);
                    if *on && lazy {
                        draft.inspect(key.clone(), true, w, cx);
                    } else if *on && !conflicts.is_empty() {
                        confirm_plugin(key.clone(), conflicts.clone(), active.clone(), w, cx);
                    } else if *on {
                        active.borrow_mut().insert(key.clone());
                    } else {
                        active.borrow_mut().remove(&key);
                    }
                    w.refresh()
                });
            let mut label = plugin_rules::display_title(&names[i].0, &title(i));
            if !names[i].0.starts_with("user/") && local_files.contains(&names[i].0) {
                label.push_str(&format!(" • {}", tr("modified")));
            }
            let tip = why.or(conflict_tip).unwrap_or_else(|| {
                if !ready {
                    tr("loading_plugin_settings").to_owned()
                } else {
                    label.clone()
                }
            });
            list = list.child(
                bar()
                    .id(("js-row", i))
                    .w_full()
                    .h(px(28.))
                    .px_1()
                    .rounded(px(4.))
                    .text_sm()
                    .when(i == selected.get(), |d| d.bg(selected_bg))
                    .when(i != selected.get(), |d| d.hover(move |h| h.bg(hover)))
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                    })
                    .child(toggle)
                    .child(
                        div()
                            .id(("js-name", i))
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .child(
                                div()
                                    .size(px(10.))
                                    .flex_none()
                                    .rounded(px(2.))
                                    .bg(rgb(color_of(i)))
                                    .border_1()
                                    .border_color(controls::overlay(cx, 0.32)),
                            )
                            .when(warning, |row| row.child(div().text_color(amber).child("⚠")))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .when((blocked || !ready) && i != selected.get(), |d| {
                                        d.opacity(0.55)
                                    })
                                    .child(label),
                            )
                            .on_click(move |_, w, _| {
                                handles[1].set_offset(Default::default());
                                selected.set(i);
                                w.refresh()
                            }),
                    ),
            );
        }
        let divider = controls::overlay(cx, 0.25);
        let left = div()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .w(relative(0.37))
            .pr_2()
            .gap_2()
            .border_r_1()
            .border_color(divider)
            .child(
                bar()
                    .w_full()
                    .child(div().flex_1().min_w_0().child(Input::new(search)))
                    .when(!query.is_empty(), |row| {
                        let field = search.clone();
                        row.child(
                            ui_button("clear-plugin-filter", cx)
                                .label("×")
                                .tooltip(tr("clear_search"))
                                .on_click(move |_, w, cx| {
                                    field.update(cx, |field, cx| {
                                        field.set_value("", w, cx);
                                        field.focus(w, cx)
                                    })
                                }),
                        )
                    }),
            )
            .when_some(profile, |d, p| {
                d.child(div().text_sm().child(format!("✓ {}", tr(p.label))))
            })
            .child(scroll(list.into_any_element(), 0));
        let root = div().flex().flex_1().min_h_0().w_full().gap_3().child(left);
        let Some(i) = current else {
            return root.child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(tr("no_results")),
            );
        };
        let key = &names[i].0;
        let info = meta.get(key).unwrap_or(&Value::Null);
        let name = title(i);
        let color = color_of(i);
        let mut desc = info["description"].as_str().unwrap_or(key).to_owned();
        if self.pending.borrow().contains(key) {
            desc = tr("loading_plugin_settings").into();
        }
        let mut overrides = Value::Null;
        let conflicts = plugin_rules::clashes(&meta, &effective, key);
        if let Some(note) = reason(key) {
            desc = format!("{note}\n{desc}");
        } else if key == "line.js" {
            let mut params = (*self.base_params).clone();
            for leader in [plugin_rules::IT, plugin_rules::EL] {
                if let Some(values) = opts.params.get(leader) {
                    for (k, v) in values {
                        params[leader][k] = v.clone();
                    }
                }
            }
            overrides = plugin_rules::line_overrides(self.lang.get(), &effective, &params);
            if let Some(max) = overrides["ParamMaxPerLine"].as_i64() {
                let leader = if self.lang.get() == "it" {
                    plugin_rules::IT
                } else {
                    plugin_rules::EL
                };
                desc = format!(
                    "{} {leader} · 2 × {max}\n{desc}",
                    tr("current_limits_set_by")
                );
            }
        }
        let all_files = names.iter().map(|(f, _)| f.clone()).collect();
        let mut declared = plugin_rules::clashes(&meta, &all_files, key);
        for id in plugin_rules::codes(info, "conflicts") {
            if !declared.iter().any(|f| {
                f.eq_ignore_ascii_case(id) || f.trim_start_matches("user/").eq_ignore_ascii_case(id)
            }) {
                declared.push(id.to_owned());
            }
        }
        let active_conflicts = display_names(&conflicts);
        declared.retain(|f| !conflicts.contains(f));
        let other_conflicts = display_names(&declared);
        let draft = self.clone();
        let file = key.clone();
        let dialog = self.clone();
        let target = name.clone();
        let change = move |w: &mut Window, cx: &mut App| {
            let opts = dialog.options.clone();
            let name = target.clone();
            pick_rgb(
                format!("{target} · {}", tr("error_color")),
                color,
                w,
                cx,
                move |c| {
                    opts.borrow_mut().colors.insert(name.clone(), c);
                },
            );
        };
        let swatch = change.clone();
        let mut details = div()
            .id(("js-details", i))
            .track_scroll(&self.scroll[1])
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .whitespace_normal()
                    .line_height(px(19.))
                    .child(desc),
            )
            .child(
                bar()
                    .child(cell(tr("error_color"), 120.))
                    .child(
                        div()
                            .id("js-color")
                            .cursor_pointer()
                            .size(px(18.))
                            .rounded_full()
                            .border_1()
                            .border_color(divider)
                            .bg(rgb(color))
                            .on_click(move |_, w, cx| swatch(w, cx)),
                    )
                    .child(div().flex_1())
                    .child(
                        ui_button("change-js-color", cx)
                            .label(tr("change"))
                            .on_click(move |_, w, cx| change(w, cx)),
                    ),
            )
            .child(
                bar()
                    .child(cell(tr("languages_2"), 120.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .child(scope(key)),
                    )
                    .child(
                        ui_button("js-languages", cx)
                            .label(tr("change"))
                            .on_click(move |_, w, cx| draft.languages(&file, w, cx)),
                    ),
            )
            .when(
                !active_conflicts.is_empty() || !other_conflicts.is_empty(),
                |d| {
                    d.child(
                        bar()
                            .items_start()
                            .child(
                                cell(tr("conflicts_with"), 120.)
                                    .when(!active_conflicts.is_empty(), |d| d.text_color(amber)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .whitespace_normal()
                                    .when(!active_conflicts.is_empty(), |d| {
                                        d.child(div().text_color(amber).child(active_conflicts))
                                    })
                                    .when(!other_conflicts.is_empty(), |d| {
                                        d.child(other_conflicts)
                                    }),
                            ),
                    )
                },
            )
            .child(div().flex_none().w_full().h(px(1.)).bg(divider));
        let has_params = info["params"].as_array().is_some_and(|p| !p.is_empty());
        if has_params {
            details = details.child(
                bar()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().flex_1().child(tr("parameter")))
                    .child(cell(tr("value"), 104.).text_center())
                    .child(div().w(relative(0.24)).child(tr("unit"))),
            );
        } else if info["error"] != true {
            details = details.child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr("no_parameters")),
            );
        }
        for (i, p) in info["params"].as_array().into_iter().flatten().enumerate() {
            let key = p[0].as_str().unwrap_or_default().to_owned();
            let locked = overrides.get(&key);
            let value = locked
                .or_else(|| opts.params.get(&name).and_then(|m| m.get(&key)))
                .unwrap_or(&p[1])
                .clone();
            let draft = self.clone();
            let name = name.clone();
            let p = p.clone();
            let polish = i18n::current() == i18n::Language::Pl;
            let mut tip = plugin_rules::parameter_label(&key, polish);
            let description = p[3].as_str().unwrap_or_default().trim();
            if !description.is_empty()
                && (!polish || tip == plugin_rules::parameter_label(&key, false))
            {
                tip = description.to_owned();
            }
            let unit = p_unit(info, i);
            if !unit.trim().is_empty() {
                tip.push_str(&format!(" ({unit})"));
            }
            details = details.child(
                bar()
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .id(("js-param-name", i))
                            .tooltip(move |w, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                            })
                            .child(key.clone()),
                    )
                    .child(
                        ui_button(("js-param", i), cx)
                            .when(locked.is_none(), |b| controls::editable_value(b, cx))
                            .w(px(104.))
                            .flex_none()
                            .label(display(&value))
                            .tooltip(display(&value))
                            .disabled(locked.is_some())
                            .on_click(move |_, w, cx| {
                                draft.edit(
                                    &name,
                                    &key,
                                    value.clone(),
                                    p[2].as_str().unwrap_or(""),
                                    p[3].as_str().unwrap_or(""),
                                    w,
                                    cx,
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(relative(0.24))
                            .flex_none()
                            .whitespace_normal()
                            .child(unit),
                    ),
            );
        }
        let settings = self.clone();
        let filename = key.clone();
        root.child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::BOLD)
                        .text_lg()
                        .whitespace_normal()
                        .child(plugin_rules::display_title(key, &name)),
                )
                .child(scroll(details.into_any_element(), 1))
                .child(
                    bar()
                        .w_full()
                        .pt_2()
                        .border_t_1()
                        .border_color(divider)
                        .child(div().flex_1())
                        .child(ui_button("new-js", cx).label(tr("js.new")).on_click({
                            let owner = owner.clone();
                            let settings = settings.clone();
                            move |_, w, cx| {
                                js_editor::new_script(owner.clone(), settings.clone(), w, cx)
                            }
                        }))
                        .child(
                            ui_button("edit-js", cx)
                                .border_1()
                                .border_color(divider)
                                .label(tr("edit_script"))
                                .on_click(move |_, w, cx| {
                                    js_editor::open(
                                        filename.clone(),
                                        owner.clone(),
                                        settings.clone(),
                                        w,
                                        cx,
                                    )
                                }),
                        ),
                ),
        )
    }
    fn edit(
        &self,
        name: &str,
        key: &str,
        value: Value,
        unit: &str,
        description: &str,
        w: &mut Window,
        cx: &mut App,
    ) {
        let title = format!(
            "{name} · {}",
            plugin_rules::parameter_label(key, i18n::current() == i18n::Language::Pl)
        );
        let description = description.to_owned();
        let unit = unit.to_owned();
        let name = name.to_owned();
        let key = key.to_owned();
        let opts = self.options.clone();
        let input = cx.new(|cx| InputState::new(w, cx).default_value(display(&value)));
        let invalid = Rc::new(Cell::new(false));
        w.open_dialog(cx, move |d, _, cx| {
            let opts = opts.clone();
            let name = name.clone();
            let key = key.clone();
            let input = input.clone();
            let invalid = invalid.clone();
            let value = value.clone();
            let unit = unit.clone();
            d.centered()
                .title(title.clone())
                .child(description.clone())
                .child(unit.clone())
                .child(Input::new(&input))
                .when(invalid.get(), |d| d.child(tr("invalid_value")))
                .footer(commands::footer("OK", Some(tr("cancel")), cx))
                .on_ok(move |_, w, cx| {
                    let raw = input.read(cx).value();
                    let s = raw.trim();
                    let parsed = if value.is_string() {
                        Some(json!(s))
                    } else {
                        serde_json::from_str::<Value>(s).ok().filter(|v| {
                            v.is_number() && value.is_number()
                                || v.is_boolean() && value.is_boolean()
                        })
                    };
                    let valid = !unit.starts_with('(')
                        || !unit.ends_with(')')
                        || !unit.contains('/')
                        || unit[1..unit.len() - 1].split('/').any(|a| a.trim() == s);
                    if valid && let Some(v) = parsed {
                        opts.borrow_mut()
                            .params
                            .entry(name.clone())
                            .or_default()
                            .insert(key.clone(), v);
                        return true;
                    }
                    invalid.set(true);
                    w.refresh();
                    false
                })
        });
    }
    fn current_choices(&self, wheel: [usize; 3]) -> plugin_rules::Choices {
        let state = self.options.borrow();
        let defaults = speed(0);
        [
            Some(state.rs_choice()),
            match (wheel, state.alt) {
                ([0, 1, 2], true) => Some(2),
                ([0, 1, 2], false) => Some(0),
                ([1, 0, 2], false) => Some(1),
                _ => None,
            },
            Some(state.hide_scenes as usize),
            (0..3).find(|&n| {
                speed(n).iter().enumerate().all(|(i, (key, v))| {
                    let value = state
                        .params
                        .get("Speed")
                        .and_then(|m| m.get(*key))
                        .or_else(|| self.base_params["Speed"].get(*key));
                    value.map_or(defaults[i].1 == *v, |x| x.as_f64() == Some(*v as f64))
                })
            }),
        ]
    }
    pub fn preset_label(&self) -> String {
        format!(
            "{} · {}",
            tr("preset"),
            preset_name(&self.options.borrow().preset)
        )
    }

    pub(super) fn presets(
        &self,
        wheel: Rc<Cell<[usize; 3]>>,
        inputs: [Entity<InputState>; 16],
        units: Rc<Cell<[bool; 3]>>,
        bindings: Shared<BTreeMap<String, String>>,
        netflix: bool,
        w: &mut Window,
        cx: &mut App,
    ) {
        let draft = self.clone();
        let initial = self.current_choices(wheel.get());
        let choices = Rc::new(Cell::new(initial));
        let saved = self.options.borrow().saved.clone();
        let current = self.options.borrow().preset.clone();
        let mut keys = preset_keys(netflix).map(str::to_owned).collect::<Vec<_>>();
        if !netflix {
            keys.extend(saved.keys().cloned());
        }
        let selected = Rc::new(Cell::new(
            keys.iter().position(|k| k == &current).unwrap_or(0),
        ));
        let keys = Rc::new(keys);
        let picked = Rc::new(Cell::new(false));
        let action = Rc::new(Cell::new(0usize));
        let error = Rc::new(Cell::new(""));
        let name = cx.new(|cx| InputState::new(w, cx).placeholder(tr("preset_name")));
        let original = [6, 7, 8, 10, 13, 14, 15].map(|i| inputs[i].read(cx).value().to_string());
        let edits = original
            .clone()
            .map(|value| cx.new(|cx| InputState::new(w, cx).default_value(value)));
        let original_units = units.get();
        let frame_flags = Rc::new(Cell::new(original_units));
        let saved = Rc::new(saved);
        w.open_dialog(cx, move |d, w, cx| {
            let key = keys[selected.get()].clone();
            let custom = saved.contains_key(&key);
            let profile = profiles().get(&key).or_else(|| saved.get(&key)).cloned();
            let selection = selected.clone();
            let values = choices.clone();
            let touched = picked.clone();
            let items = keys.clone();
            let user = saved.clone();
            let fields = edits.clone();
            let defaults = original.clone();
            let flags = frame_flags.clone();
            let reset = action.clone();
            let clear = error.clone();
            let selector = controls::dropdown("preset-choice", preset_name(&key), false, cx)
                .w(px(250.))
                .dropdown_menu(move |mut menu, _, _| {
                    for (idx, id) in items.iter().enumerate() {
                        let selection = selection.clone();
                        let values = values.clone();
                        let touched = touched.clone();
                        let fields = fields.clone();
                        let reset = reset.clone();
                        let clear = clear.clone();
                        let flags = flags.clone();
                        let mut next = initial;
                        let mut text = defaults.clone();
                        let mut units = original_units;
                        if let Some(n) = BEHAVIOR.iter().position(|&x| x == id) {
                            next = plugin_rules::preset(n);
                        } else if let Some(p) = profiles().get(id).or_else(|| user.get(id)) {
                            next[2] = Some(usize::from(!p.show));
                            if p.rs23 {
                                next[0] = Some(1);
                            }
                            if let Some(target) = p.target {
                                next[0] = Some(target.min(4));
                            }
                            units = p.frames;
                            for (field, n) in
                                text.iter_mut().zip(p.timing.into_iter().chain(p.offsets))
                            {
                                *field = n.to_string();
                            }
                        }
                        menu = menu.item(
                            PopupMenuItem::new(preset_name(id))
                                .checked(selection.get() == idx)
                                .on_click(move |_, w, cx| {
                                    for (field, value) in fields.iter().zip(&text) {
                                        field.update(cx, |f, cx| f.set_value(value.clone(), w, cx));
                                    }
                                    reset.set(0);
                                    clear.set("");
                                    flags.set(units);
                                    selection.set(idx);
                                    touched.set(true);
                                    values.set(next);
                                    w.refresh();
                                }),
                        );
                    }
                    menu.scrollable(true).max_h(px(380.))
                });
            let mut panel = div()
                .flex()
                .flex_col()
                .gap_3()
                .id("preset-options")
                .max_h(w.viewport_size().height * 0.68)
                .overflow_y_scroll()
                .pr_4()
                .child(bar().child(tr("preset")).child(selector));
            if key.is_empty() {
                panel = panel.child(div().text_sm().child(tr("preset.keep")));
            }
            if !netflix {
                let mode = action.clone();
                let mut actions = bar().flex_wrap();
                for (id, label) in [(1, "save_as"), (2, "replace"), (3, "delete")] {
                    if id > 1 && !custom {
                        continue;
                    }
                    let mode = mode.clone();
                    let clear = error.clone();
                    actions = actions.child(
                        ui_button(("preset-action", id), cx)
                            .label(tr(label))
                            .indicate(mode.get() == id, cx)
                            .on_click(move |_, w, _| {
                                mode.set(if mode.get() == id { 0 } else { id });
                                clear.set("");
                                w.refresh();
                            }),
                    );
                }
                panel = panel.child(actions);
                if action.get() == 1 {
                    panel = panel
                        .child(Input::new(&name).aria_label(tr("preset_name")))
                        .child(
                            div()
                                .text_sm()
                                .child(tr("choose_a_unique_name_confirm_changes_in_preferences")),
                        );
                }
                if action.get() == 3 {
                    panel = panel.child(format!("{} «{}»?", tr("delete"), key));
                }
                if !error.get().is_empty() {
                    panel = panel.child(tr(error.get()));
                }
                if let Some(p) = &profile {
                    let count = p.active.values().filter(|&&v| v).count();
                    panel = panel.child(div().text_sm().child(format!(
                        "{} · {}     {} · ✓ {}   × {}",
                        tr("dictionary_language"),
                        p.dictionary,
                        tr("js_plugins"),
                        count,
                        p.active.len() - count
                    )));
                }
                if action.get() == 1
                    || action.get() == 2
                    || profile.as_ref().is_some_and(|p| p.shortcuts.is_some())
                {
                    panel = panel.child(div().text_sm().child(format!(
                        "✓ {} · {}",
                        tr("hotkeys"),
                        tr("normal_timing_edit")
                    )));
                }
                let labels = [
                    "minimum_duration_ms",
                    "maximum_duration_ms",
                    "maximum_cps",
                    "minimum_gap_ms",
                    "start_before_scene_change",
                    "stop_after_scene_change",
                    "filter_inside_subtitle",
                ];
                let mut grid = div().flex().flex_col().flex_none().gap_1();
                for (i, label) in labels.into_iter().enumerate() {
                    let unit = if i < 4 {
                        ""
                    } else if frame_flags.get()[i - 4] {
                        tr("frames")
                    } else {
                        "ms"
                    };
                    grid = grid.child(
                        bar()
                            .child(div().flex_1().child(tr(label)))
                            .child(
                                div()
                                    .w(px(95.))
                                    .child(Input::new(&edits[i]).aria_label(tr(label))),
                            )
                            .child(cell(unit, 76.)),
                    );
                }
                panel = panel.child(grid);
            }
            let has_profile = profile.is_some();
            let rows: [(&str, &[&str]); 4] = [
                (
                    "reading_speed_target_when_extending_subtitles",
                    &[
                        "RS 20 · Spirit",
                        "RS 23 · VSS 2 / Enhanced",
                        "good",
                        "a_bit_fast",
                        "fast_acceptable",
                    ],
                ),
                (
                    "mouse_wheel",
                    &[
                        "spirit_wheel_scrolls_ctrl_wheel_zooms",
                        "vss_2_wheel_zooms_ctrl_wheel_scrolls",
                        "enhanced_wheel_scrolls_alt_wheel_zooms",
                    ],
                ),
                ("scene_changes", &[]),
                (
                    "speed_check",
                    &[
                        "spirit_rs_25_cps_limit_fixes_stay_within",
                        "vss_2_rs_and_30_cps_skips_up",
                        "enhanced_like_vss_2_may_start_up_to",
                    ],
                ),
            ];
            for (i, (title, labels)) in rows.into_iter().enumerate() {
                if has_profile && (i == 1 || i == 3) {
                    continue;
                }
                let choose = |j: usize| {
                    let c = choices.clone();
                    move |w: &mut Window| {
                        let mut v = c.get();
                        v[i] = Some(j);

                        c.set(v);
                        w.refresh();
                    }
                };
                if i == 2 {
                    let toggle = choose(usize::from(choices.get()[2] == Some(0)));
                    panel = panel.child(
                        div()
                            .pt_2()
                            .border_t_1()
                            .border_color(controls::overlay(cx, 0.16))
                            .child(
                                Checkbox::new("preset-scenes")
                                    .label(tr("show_scene_changes"))
                                    .checked(choices.get()[2] == Some(0))
                                    .on_change(move |_, w, _| toggle(w)),
                            ),
                    );
                    continue;
                }
                let mut section = div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pt_2()
                    .border_t_1()
                    .border_color(controls::overlay(cx, 0.16))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(tr(title)));
                for (j, &label) in labels.iter().enumerate() {
                    let change = choose(j);
                    section = section.child(
                        dot_radio(
                            ("js-choice", i * 5 + j),
                            if i == 0 {
                                rs_label(j)
                            } else {
                                tr(label).to_owned()
                            },
                            choices.get()[i] == Some(j),
                            cx,
                        )
                        .on_change(move |_, _, w, _| change(w)),
                    );
                }
                panel = panel.child(section);
            }
            let draft = draft.clone();
            let wheel = wheel.clone();
            let c = choices.clone();
            let inputs = inputs.clone();
            let units = units.clone();
            let bindings = bindings.clone();
            let apply = picked.get();
            let edits = edits.clone();
            let flags = frame_flags.get();
            let name = name.clone();
            let error = error.clone();
            let action = action.get();
            d.centered()
                .w(px(630.))
                .title(tr("preset"))
                .child(panel)
                .footer(commands::footer(
                    match action {
                        1 => tr("save"),
                        2 => tr("replace"),
                        3 => tr("delete"),
                        _ => "OK",
                    },
                    Some(tr("cancel")),
                    cx,
                ))
                .on_ok(move |_, w, cx| {
                    let v = c.get();
                    if action == 3 {
                        let mut o = draft.options.borrow_mut();
                        o.saved.remove(&key);
                        if o.preset == key {
                            o.preset.clear();
                        }
                        return true;
                    }
                    let label = if action == 1 {
                        name.read(cx).value().trim().to_owned()
                    } else {
                        key.clone()
                    };
                    if action == 1
                        && (label.is_empty()
                            || label.eq_ignore_ascii_case(tr("none"))
                            || reserved_name(
                                &label,
                                draft.options.borrow().saved.keys().map(String::as_str),
                            ))
                    {
                        error.set("enter_an_unused_name");
                        w.refresh();
                        return false;
                    }
                    let nums = edits
                        .each_ref()
                        .map(|f| f.read(cx).value().trim().parse::<u64>().unwrap_or(u64::MAX));
                    if !netflix
                        && (nums.iter().any(|&v| v > 60000)
                            || nums[2] > 999
                            || (nums[1] != 0 && nums[0] > nums[1]))
                    {
                        error.set("invalid_value");
                        w.refresh();
                        return false;
                    }
                    if apply && let Some(p) = &profile {
                        draft.apply_profile(p);
                        if let Some(map) = &p.shortcuts {
                            bindings.replace(map.clone());
                        }
                        if let Some((map, alt)) = p.mouse
                            && map.iter().all(|&x| x < 3)
                        {
                            wheel.set(map);
                            draft.options.borrow_mut().alt = alt;
                        }
                    }
                    if !netflix {
                        units.set(flags);
                        for (i, value) in [6, 7, 8, 10, 13, 14, 15].into_iter().zip(nums) {
                            inputs[i]
                                .update(cx, |field, cx| field.set_value(value.to_string(), w, cx));
                        }
                    }
                    let mut o = draft.options.borrow_mut();
                    if apply || action != 0 || v != initial {
                        o.preset = label.clone();
                    }
                    o.set_rs(v[0].unwrap_or(0));
                    o.hide_scenes = v[2] == Some(1);
                    if !has_profile {
                        if (apply && !key.is_empty()) || v[1] != initial[1] {
                            if let Some(n) = v[1] {
                                o.alt = n == 2;
                                wheel.set(if n == 1 { [1, 0, 2] } else { [0, 1, 2] });
                            }
                        }
                        if ((apply && !key.is_empty()) || v[3] != initial[3])
                            && let Some(n) = v[3]
                        {
                            for (k, x) in speed(n) {
                                o.params
                                    .entry("Speed".into())
                                    .or_default()
                                    .insert(k.into(), json!(x));
                            }
                        }
                    }
                    if action == 1 || action == 2 {
                        let [a, b, c, d, e, f, g] = nums;
                        let snapshot = Profile {
                            timing: [a, b, c, d],
                            offsets: [e, f, g],
                            frames: flags,
                            target: Some(o.rs_choice()),
                            rs23: o.rs23,
                            show: !o.hide_scenes,
                            dictionary: draft.dictionary.get().map_or("", |d| d.code).to_owned(),
                            mouse: Some((wheel.get(), o.alt)),
                            shortcuts: Some(bindings.borrow().clone()),
                            params: o.params.clone(),
                            active: draft
                                .names
                                .borrow()
                                .iter()
                                .map(|(file, _)| {
                                    (file.clone(), draft.active.borrow().contains(file))
                                })
                                .chain(
                                    draft
                                        .active
                                        .borrow()
                                        .iter()
                                        .cloned()
                                        .map(|file| (file, true)),
                                )
                                .collect(),
                        };
                        o.saved.insert(label, snapshot);
                    }
                    true
                })
        });
    }
}
fn p_unit(info: &Value, i: usize) -> String {
    info["params"][i][2].as_str().unwrap_or("").to_string()
}

fn confirm_plugin(
    key: String,
    others: Vec<String>,
    active: Shared<BTreeSet<String>>,
    w: &mut Window,
    cx: &mut App,
) {
    w.open_dialog(cx, move |d, _, cx| {
        let active = active.clone();
        let key = key.clone();
        let others = others.clone();
        d.centered()
            .w(px(480.))
            .title(tr("plugin_conflict"))
            .child(format!("{} {key}", tr("enable")))
            .child(format!("{} {}", tr("this_will_disable"), others.join(", ")))
            .footer(commands::footer(tr("switch"), Some(tr("cancel")), cx))
            .on_ok(move |_, w, _| {
                let mut set = active.borrow_mut();
                for other in &others {
                    set.remove(other);
                }
                set.insert(key.clone());
                w.refresh();
                true
            })
    });
}

impl Draft {
    fn languages(&self, file: &str, w: &mut Window, cx: &mut App) {
        use plugin_rules::Scope;
        if file.starts_with("user/") && !self.metadata.borrow().contains_key(file) {
            self.inspect(file.to_owned(), false, w, cx);
            return;
        }
        let info = self
            .metadata
            .borrow()
            .get(file)
            .cloned()
            .unwrap_or_default();
        let (mode, set) = match self.options.borrow().languages.get(file).cloned() {
            None => (0, BTreeSet::new()),
            Some(Scope::All) => (1, BTreeSet::new()),
            Some(Scope::Only(set)) => (2, set),
            Some(Scope::Except(set)) => (3, set),
        };
        let mode = Rc::new(Cell::new(mode));
        let include = plugin_rules::codes(&info, "languages").collect::<Vec<_>>();
        let exclude = plugin_rules::codes(&info, "excluded").collect::<Vec<_>>();
        let mut summary = if include.is_empty() {
            tr("all_languages").to_string()
        } else {
            include.join(", ")
        };
        if !exclude.is_empty() {
            summary.push_str(&format!(" · {} {}", tr("except"), exclude.join(", ")));
        }
        let conflict = plugin_rules::codes(&info, "conflicts")
            .collect::<Vec<_>>()
            .join(", ");
        let pl = i18n::current() == i18n::Language::Pl;
        let mut catalog = BTreeMap::new();
        for d in spelling::catalog() {
            catalog
                .entry(plugin_rules::language(d.code).to_owned())
                .or_insert(if pl { d.polish } else { d.name });
        }
        for &(code, key) in speech_languages::LANGUAGES {
            catalog.insert(code.to_owned(), tr(key));
        }
        for code in include
            .iter()
            .chain(exclude.iter())
            .map(|v| plugin_rules::language(v))
            .chain(set.iter().map(String::as_str))
        {
            catalog.entry(code.to_owned()).or_insert("");
        }
        let mut items = catalog.into_iter().collect::<Vec<_>>();
        items.sort_by_key(|(_, name)| name.to_lowercase());
        let selected = Rc::new(RefCell::new(set));
        let file = file.to_owned();
        let options = self.options.clone();
        let search =
            cx.new(|cx| InputState::new(w, cx).placeholder(tr("search_by_language_or_code")));
        let scroll = ScrollHandle::new();
        let reset = scroll.clone();
        w.subscribe(
            &search,
            cx,
            move |_, e: &gpui_kit::component::input::InputEvent, w, _| {
                if matches!(e, gpui_kit::component::input::InputEvent::Change) {
                    reset.set_offset(Default::default());
                    w.refresh()
                }
            },
        )
        .detach();
        w.open_dialog(cx, move |d, _, cx| {
            let mut panel = div().flex().flex_col().gap_1().child(file.clone());
            if !conflict.is_empty() {
                panel = panel.child(format!("{} · {conflict}", tr("plugin_conflict")));
            }
            for (i, label) in [
                format!("{} · {summary}", tr("as_defined_by_script")),
                tr("all_languages").into(),
                tr("only_selected_languages").into(),
                tr("all_except_selected_languages").into(),
            ]
            .into_iter()
            .enumerate()
            {
                let choice = mode.clone();
                panel = panel.child(
                    dot_radio(("lang-choice", i), label, choice.get() == i, cx).on_change(
                        move |_, _, w, _| {
                            choice.set(i);
                            w.refresh()
                        },
                    ),
                );
            }
            if mode.get() >= 2 {
                let query = search.read(cx).value().trim().to_lowercase();
                let mut list = div()
                    .id("js-lang-list")
                    .track_scroll(&scroll)
                    .h(px(190.))
                    .overflow_y_scroll();
                let mut matches = 0;
                for (i, (code, name)) in items.iter().enumerate() {
                    if !code.contains(&query) && !name.to_lowercase().contains(&query) {
                        continue;
                    }
                    matches += 1;
                    let code = code.clone();
                    let set = selected.clone();
                    let checked = set.borrow().contains(&code);
                    list = list.child(
                        div().h(px(25.)).child(
                            Checkbox::new(("lang-check", i))
                                .label(format!("{name} · {code}"))
                                .checked(checked)
                                .on_change(move |on, w, _| {
                                    if *on {
                                        set.borrow_mut().insert(code.clone());
                                    } else {
                                        set.borrow_mut().remove(&code);
                                    }
                                    w.refresh()
                                }),
                        ),
                    );
                }
                if matches == 0 {
                    list = list.child(tr("no_results"));
                }
                panel = panel
                    .child(Input::new(&search))
                    .child(controls::scroll_column(list, &scroll))
                    .child(i18n::counted("count.languages", selected.borrow().len()));
            }
            let mode = mode.clone();
            let file = file.clone();
            let options = options.clone();
            let selected = selected.clone();
            d.centered()
                .w(px(490.))
                .title(tr("language_restrictions"))
                .child(panel)
                .footer(commands::footer("OK", Some(tr("cancel")), cx))
                .on_ok(move |_, w, _| {
                    let mut opts = options.borrow_mut();
                    let set = selected.borrow().clone();
                    let scope = match mode.get() {
                        1 => Some(Scope::All),
                        2 => Some(Scope::Only(set)),
                        3 => Some(Scope::Except(set)),
                        _ => None,
                    };
                    if let Some(scope) = scope {
                        opts.languages.insert(file.clone(), scope);
                    } else {
                        opts.languages.remove(&file);
                    }
                    w.refresh();
                    true
                })
        });
    }
}

pub(super) fn pick_rgb(
    title: String,
    color: u32,
    w: &mut Window,
    cx: &mut App,
    apply: impl Fn(u32) + 'static,
) {
    let picker = cx.new(|cx| ColorPickerState::new(w, cx).default_value(rgb(color)));
    let apply = Rc::new(apply);
    let invalid = Rc::new(Cell::new(false));
    w.open_dialog(cx, move |d, w, cx| {
        let apply = apply.clone();
        let invalid = invalid.clone();
        let input = picker.read(cx).hex_input().clone();
        d.centered()
            .title(title.clone())
            .child(ColorPicker::new(&picker).inline_rgb(w, cx))
            .when(invalid.get(), |d| {
                d.child(format!("{} (#RRGGBB)", tr("invalid_value")))
            })
            .footer(commands::footer("OK", Some(tr("cancel")), cx))
            .on_ok(move |_, w, cx| {
                let raw = input.read(cx).value();
                let hex = raw.trim_start_matches('#');
                if hex.len() == 6
                    && let Ok(c) = u32::from_str_radix(hex, 16)
                {
                    apply(c);
                    return true;
                }
                invalid.set(true);
                w.refresh();
                false
            })
    });
}

#[core::prelude::v1::test]
fn reading_speed_choices_preserve_existing_settings() {
    let mut options = Options::default();
    assert_eq!(options.rs_target(), (0, 2000));
    options.rs23 = true;
    assert_eq!(options.rs_target(), (0, 2300));
    for (i, expected) in [(0, 2000), (1, 2695), (2, 3095), (3, 3495)]
        .into_iter()
        .enumerate()
    {
        options.set_rs([0, 2, 3, 4][i]);
        assert_eq!(options.rs_target(), expected);
    }
}

#[core::prelude::v1::test]
fn subtitle_profiles_keep_check_thresholds_separate() {
    assert_eq!(profiles().len(), 14);
    for profile in profiles().values() {
        assert!(spelling::find(&profile.dictionary).is_some());
        assert!(profile.timing[0] <= profile.timing[1]);
    }
    let sw = &profiles()["SW4_UK_EN"];
    assert_eq!(sw.timing, [1000, 5000, 18, 240]);
    assert_eq!(sw.params["Duration"]["ParamStrictMinDuration"], 800);
    assert_eq!(sw.offsets, [120, 120, 480]);
    assert!(!sw.rs23);
    assert!(profiles()["VSS2_EL"].rs23);
}

#[core::prelude::v1::test]
fn preset_catalog_and_custom_names() {
    assert_eq!(preset_keys(false).count(), 18);
    assert_eq!(
        preset_keys(true).collect::<Vec<_>>(),
        ["", "Spirit", "VSS 2", "Enhanced"]
    );
    for key in ["sw4 uk en", "ITASA_IT", "Enhanced", "żółć"] {
        assert!(reserved_name(key, ["ŻÓŁĆ"].into_iter()));
    }
    assert!(!reserved_name("My series", ["Film"].into_iter()));
}

#[core::prelude::v1::test]
fn saved_profile_round_trip() {
    let mut profile = profiles()["SW4_UK_EN"].clone();
    assert!(profile.shortcuts.is_none());
    profile.shortcuts = Some(BTreeMap::from([
        ("play".into(), "f1".into()),
        ("timing:play".into(), "f2".into()),
        ("edit:play".into(), String::new()),
    ]));
    profile.target = Some(3);
    profile.frames = [true, false, false];
    profile.mouse = Some(([1, 0, 2], false));
    let copy: Profile = serde_json::from_str(&serde_json::to_string(&profile).unwrap()).unwrap();
    assert_eq!(copy.shortcuts, profile.shortcuts);
    assert_eq!(copy.params, profile.params);
    assert_eq!(copy.active, profile.active);
    assert_eq!(copy.frames, profile.frames);
    assert_eq!(copy.mouse, profile.mouse);
    assert_eq!(copy.target, Some(3));
}
