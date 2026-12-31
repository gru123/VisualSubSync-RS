use super::*;
use gpui_kit::component::input::{
    CompletionProvider, Editor as Code, EditorState, InputEvent, RopeExt, TabSize,
};
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, Position, TextEdit,
};
use script_file::ScriptFile;
use serde_json::{Value, json};
use std::rc::Rc;

struct Api;
impl gpui_kit::component::input::DefinitionProvider for Api {
    fn definitions(
        &self,
        rope: &ropey::Rope,
        offset: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<Vec<lsp_types::LocationLink>>> {
        let text = rope.clone();
        cx.background_executor().spawn(async move {
            let Some([origin, target]) = js_syntax::definition(&text.to_string(), offset) else {
                return Ok(vec![]);
            };
            let range = |r: std::ops::Range<usize>| {
                lsp_types::Range::new(
                    text.offset_to_position(r.start),
                    text.offset_to_position(r.end),
                )
            };
            let target_range = range(target);
            Ok(vec![lsp_types::LocationLink {
                origin_selection_range: Some(range(origin)),
                target_uri: "file:///plugin.js".parse().unwrap(),
                target_range,
                target_selection_range: target_range,
            }])
        })
    }
}
impl gpui_kit::component::input::CodeActionProvider for Api {
    fn id(&self) -> SharedString {
        "vss-js".into()
    }
    fn code_actions(
        &self,
        state: Entity<EditorState>,
        range: std::ops::Range<usize>,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<Vec<lsp_types::CodeAction>>> {
        let text = state.read(cx).value().to_string();
        let (start, end, new, remove) = js_syntax::toggle_comments(&text, range);
        let old = &text[start..end];
        Task::ready(Ok(vec![lsp_types::CodeAction {
            title: tr(if remove {
                "uncomment_lines"
            } else {
                "comment_lines"
            })
            .into(),
            data: Some(json!([start, end, old, new])),
            ..Default::default()
        }]))
    }
    fn perform_code_action(
        &self,
        state: Entity<EditorState>,
        action: lsp_types::CodeAction,
        _: bool,
        w: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<()>> {
        if let Ok((start, end, old, new)) = serde_json::from_value::<(usize, usize, String, String)>(
            action.data.unwrap_or_default(),
        ) {
            w.defer(cx, move |w, cx| {
                state.update(cx, |field, cx| {
                    if field.value().get(start..end) == Some(old.as_str()) {
                        field.set_selected_range(start..end, cx);
                        field.replace(new, w, cx);
                        field.focus(w, cx);
                    }
                })
            });
        }
        Task::ready(Ok(()))
    }
}
fn api_manual() -> &'static str {
    js_syntax::api_manual(i18n::current())
}
fn manual_editor(w: &mut Window, cx: &mut Context<EditorState>) -> EditorState {
    use gpui_kit::component::input::TextDecoration;
    let dark = cx.theme().mode.is_dark();
    let mut text = String::new();
    let mut styles = Vec::new();
    let mut push = |part: &str, dark_rgb, light_rgb, bold: bool| {
        let start = text.len();
        text.push_str(part);
        styles.push(TextDecoration::new(
            start..text.len(),
            HighlightStyle {
                color: Some(rgb(if dark { dark_rgb } else { light_rgb }).into()),
                font_weight: bold.then_some(FontWeight::BOLD),
                ..Default::default()
            },
        ));
    };
    let mut example = false;
    for (i, line) in api_manual().lines().enumerate() {
        if line.is_empty() {
            example = false;
            push("\n", 0, 0, false);
        } else if i == 0 || (!example && !line.contains(' ') && !line.starts_with('>')) {
            push(&format!("{line}\n"), 0x89baff, 0x184d9d, true);
        } else if let Some((sig, desc)) = line.split_once(" — ") {
            push(&format!("{sig}\n"), 0x62dfcc, 0x006a61, true);
            push(&format!("{desc}\n\n"), 0xe1e4eb, 0x272b35, false);
        } else if i == 1 || line.starts_with("> ") {
            push(
                &format!("{}\n\n", line.trim_start_matches("> ")),
                0xb6bed0,
                0x52596c,
                false,
            );
        } else {
            if !example {
                push(
                    tr("js.example"),
                    0xe49acf,
                    0x92366b,
                    true,
                );
            }
            example = true;
            push(&format!("{line}\n"), 0xf2ce86, 0x855019, false);
        }
    }
    let mut field = EditorState::new(w, cx)
        .searchable(true)
        .soft_wrap(true)
        .line_number(false)
        .default_value(text);
    field.create_decorations_collection(styles, cx);
    field
}
impl gpui_kit::component::input::HoverProvider for Api {
    fn hover(
        &self,
        text: &ropey::Rope,
        offset: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<Option<lsp_types::Hover>>> {
        let text = text.clone();
        let manual = api_manual();
        let delay = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(450));
        cx.background_executor().spawn(async move {
            delay.await;
            Ok(
                js_syntax::api_hover(&text.to_string(), offset, manual).map(|(r, description)| {
                    lsp_types::Hover {
                        contents: lsp_types::HoverContents::Scalar(
                            lsp_types::MarkedString::String(description),
                        ),
                        range: Some(lsp_types::Range::new(
                            text.offset_to_position(r.start),
                            text.offset_to_position(r.end),
                        )),
                    }
                }),
            )
        })
    }
}
impl CompletionProvider for Api {
    fn is_completion_trigger(&self, _: usize, text: &str, _: &mut App) -> bool {
        text == "." || text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    }
    fn completions(
        &self,
        rope: &ropey::Rope,
        offset: usize,
        _: lsp_types::CompletionContext,
        _: &mut Window,
        _: &mut App,
    ) -> Task<anyhow::Result<CompletionResponse>> {
        let end = rope.offset_to_position(offset);
        let line = rope
            .slice(rope.line_start_offset(end.line as usize)..offset)
            .to_string();
        let token = line
            .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
            .next()
            .unwrap_or("");
        let (obj, prefix) = token.rsplit_once('.').unwrap_or(("", ""));
        let start = rope.offset_to_position(offset - prefix.len());
        let Some(group) = js_syntax::api_group(obj) else {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        };
        let items = js_syntax::api_members(api_manual(), group)
            .filter(|(sig, _)| *sig != "ParamLimit")
            .filter_map(|(sig, desc)| {
                let label = sig.split('(').next()?;
                if !label
                    .to_ascii_lowercase()
                    .starts_with(&prefix.to_ascii_lowercase())
                {
                    return None;
                }
                Some(CompletionItem {
                    label: label.into(),
                    kind: Some(if sig.contains('(') {
                        CompletionItemKind::METHOD
                    } else {
                        CompletionItemKind::FIELD
                    }),
                    detail: Some(format!("{obj}.{sig}")),
                    documentation: Some(lsp_types::Documentation::String(desc.into())),
                    text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                        range: lsp_types::Range { start, end },
                        new_text: if sig.ends_with("()") { sig } else { label }.into(),
                    })),
                    ..Default::default()
                })
            })
            .collect();
        Task::ready(Ok(CompletionResponse::Array(items)))
    }
}

struct ScriptEditor {
    file: ScriptFile,
    metadata_input: String,
    code: Entity<EditorState>,
    api: Option<Entity<EditorState>>,
    wrap: bool,
    saved: String,
    owner: WeakEntity<Editor>,
    draft: plugin_settings::Draft,
    message: String,
    busy: bool,
    saving: bool,
    dirty: bool,
    marked_pair: Option<[usize; 2]>,
    marks: gpui_kit::component::input::TextDecorationCollection,
    tree: Option<tree_sitter::Tree>,
    parse: Option<Task<()>>,
}
pub fn open(
    key: String,
    owner: WeakEntity<Editor>,
    draft: plugin_settings::Draft,
    w: &mut Window,
    cx: &mut App,
) {
    let task = cx.background_executor().spawn(async move {
        let original = plugins::originals().remove(&key);
        ScriptFile::open(&speakers::home().join("jsplugin"), key, original)
    });
    w.spawn(cx, async move |cx| {
        let result = task.await;
        let _ = cx.update(|w, cx| match result {
            Ok(file) => show_editor(file, owner, draft, cx),
            Err(e) => {
                let msg = e.to_string();
                w.open_dialog(cx, move |d, _, _| d.title("JavaScript").child(msg.clone()));
            }
        });
    })
    .detach();
}

pub fn new_script(
    owner: WeakEntity<Editor>,
    draft: plugin_settings::Draft,
    w: &mut Window,
    cx: &mut App,
) {
    let input = cx.new(|cx| InputState::new(w, cx));
    script_name(owner, draft, input, String::new(), w, cx);
}

fn script_name(
    owner: WeakEntity<Editor>,
    draft: plugin_settings::Draft,
    input: Entity<InputState>,
    message: String,
    w: &mut Window,
    cx: &mut App,
) {
    w.open_dialog(cx, move |d, _, cx| {
        let (input, owner, draft) = (input.clone(), owner.clone(), draft.clone());
        d.centered()
            .title(tr("js.new"))
            .child(Input::new(&input))
            .child(message.clone())
            .footer(commands::footer("OK", Some(tr("cancel")), cx))
            .on_ok(move |_, w, cx| {
                let name = input.read(cx).value().to_string();
                let (input, owner, draft) = (input.clone(), owner.clone(), draft.clone());
                let task = cx.background_executor().spawn(async move {
                    ScriptFile::draft(
                        &speakers::home().join("jsplugin"),
                        &name,
                        plugins::originals().into_keys(),
                    )
                });
                w.spawn(cx, async move |cx| {
                    let result = task.await;
                    let _ = cx.update(|w, cx| match result {
                        Ok(file) => show_editor(file, owner, draft, cx),
                        Err(e) => {
                            let message = match e.kind() {
                                std::io::ErrorKind::AlreadyExists => tr("js.exists").into(),
                                std::io::ErrorKind::InvalidInput => tr("js.invalid").into(),
                                _ => e.to_string(),
                            };
                            script_name(owner, draft, input, message, w, cx);
                        }
                    });
                })
                .detach();
                true
            })
    });
}

fn show_editor(
    file: ScriptFile,
    owner: WeakEntity<Editor>,
    draft: plugin_settings::Draft,
    cx: &mut App,
) {
    let Ok(metadata_input) = owner.read_with(cx, |v, cx| v.plugin_input(&[], cx)) else {
        return;
    };
    let bounds = Bounds::centered(None, size(px(970.), px(720.)), cx);
    gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(680.), px(420.))),
            ..Default::default()
        },
        cx,
        move |w, cx| {
            let view = cx.new(|cx: &mut Context<ScriptEditor>| {
                let dirty = file.is_new();
                let saved = file.initial_code().replace("\r\n", "\n");
                let code = cx.new(|cx| {
                    let mut field = EditorState::new(w, cx)
                        .language("javascript")
                        .soft_wrap(true)
                        .line_number(true)
                        .searchable(true)
                        .tab_size(TabSize {
                            tab_size: 4,
                            hard_tabs: false,
                        })
                        .default_value(saved.clone());
                    field.lsp_mut().completion_provider = Some(Rc::new(Api));
                    field.lsp_mut().hover_provider = Some(Rc::new(Api));
                    field.lsp_mut().definition_provider = Some(Rc::new(Api));
                    field.lsp_mut().code_action_providers.push(Rc::new(Api));
                    field
                });
                cx.subscribe_in(&code, w, |this, field, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        let source = field.read(cx).value().to_string();
                        this.dirty = this.file.is_new() || source != this.saved;
                        field.update(cx, |field, cx| {
                            field.clear_hover_state(cx);
                            if let Some(d) = field.diagnostics_mut() {
                                d.clear();
                            }
                            cx.notify()
                        });
                        this.reparse(source, cx);
                        if !this.busy {
                            this.message.clear();
                        }
                        cx.notify()
                    }
                })
                .detach();
                cx.observe(&code, |this, _, cx| this.brackets(cx)).detach();
                let marks = code.update(cx, |field, cx| {
                    field.create_decorations_collection(vec![], cx)
                });
                let mut editor = ScriptEditor {
                    api: None,
                    wrap: true,
                    marked_pair: None,
                    marks,
                    file,
                    metadata_input,
                    code,
                    saved,
                    owner,
                    draft,
                    message: String::new(),
                    busy: false,
                    saving: false,
                    dirty,
                    tree: None,
                    parse: None,
                };
                editor.reparse(editor.saved.clone(), cx);
                editor
            });
            let weak = view.downgrade();
            w.on_window_should_close(cx, move |w, cx| {
                if w.has_active_dialog(cx) || weak.read_with(cx, |v, _| v.saving).unwrap_or(false) {
                    return false;
                }
                if !weak.read_with(cx, |v, _| v.dirty).unwrap_or(false) {
                    return true;
                }
                w.open_alert_dialog(cx, |a, _, cx| {
                    a.centered()
                        .confirm()
                        .title(commands::centered(tr("unsaved_changes")))
                        .description(commands::centered(tr("discard_unsaved_changes")))
                        .footer(commands::footer(tr("yes"), Some(tr("cancel")), cx))
                        .on_ok(|_, w, cx| {
                            w.defer(cx, |w, _| w.remove_window());
                            true
                        })
                });
                false
            });
            let code = view.read(cx).code.clone();
            w.on_next_frame(move |w, cx| {
                w.activate_window();
                code.update(cx, |f, cx| f.focus(w, cx));
            });
            view
        },
    )
    .detach_and_log_err(cx);
}

fn preview_script(input: &str, source: &str) -> Result<String, String> {
    let run = |request| js_engine::run(input, source, &request, plugins::measure);
    run(json!({"metadata":true}))?;
    let result = run(json!({}))?;
    let mut lines = Vec::new();
    if let Some(hits) = result["hits"].as_array() {
        lines.push(format!("HasError · {}", hits.len()));
        for hit in hits.iter().take(100) {
            lines.push(format!(
                "#{}  {}",
                hit["i"].as_u64().unwrap_or_default() + 1,
                hit["label"].as_str().unwrap_or_default()
            ));
        }
    }
    let mut logs = vec![result.clone()];
    let fixes = result["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|h| h["fix"] == true)
        .map(|h| h["i"].clone())
        .collect::<Vec<_>>();
    if !fixes.is_empty() {
        lines.push(format!("FixError · {}", fixes.len()));
        logs.push(run(json!({"fixes":fixes}))?);
    }
    for action in result["actions"].as_array().into_iter().flatten().take(8) {
        lines.push(format!("▶ {}", action["label"]));
        logs.push(run(json!({"action":action["id"]}))?);
    }
    for log in logs {
        for key in ["logs", "changes", "actors", "deleted"] {
            for item in log[key].as_array().into_iter().flatten().take(50) {
                lines.push(format!(
                    "{key} · {}",
                    item.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| item.to_string())
                ));
            }
        }
    }
    Ok(lines.join("\n").chars().take(12000).collect())
}
impl ScriptEditor {
    fn toggle_wrap(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.wrap = !self.wrap;
        self.code
            .update(cx, |field, cx| field.set_soft_wrap(self.wrap, w, cx));
        cx.notify();
    }

    fn brackets(&mut self, cx: &mut Context<Self>) {
        let field = self.code.read(cx);
        let pair = self
            .tree
            .as_ref()
            .and_then(|tree| js_syntax::pair(tree, field.cursor()));
        // marks.set notifies the same code entity we observe, even for an
        // identical empty collection. Break the feedback loop before writing.
        if self.marked_pair == pair {
            return;
        }
        self.marked_pair = pair;
        let decorations = pair
            .into_iter()
            .flatten()
            .map(|pos| {
                gpui_kit::component::input::TextDecoration::new(
                    pos..pos + 1,
                    HighlightStyle {
                        background_color: Some(rgba(0x489af975).into()),
                        font_weight: Some(FontWeight::BOLD),
                        ..Default::default()
                    },
                )
            })
            .collect::<Vec<_>>();
        self.marks.set(decorations, cx);
    }
    fn reparse(&mut self, source: String, cx: &mut Context<Self>) {
        self.tree = None;
        self.brackets(cx);
        self.parse = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(130))
                .await;
            let tree = cx
                .background_executor()
                .spawn(async move { js_syntax::parse(&source) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.tree = tree;
                this.brackets(cx)
            });
        }));
    }
    fn run(&mut self, save: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let source = self.code.read(cx).value().to_string();
        let input = self.owner.read_with(cx, |v, cx| {
            let mut rows = v.rows.clone();
            if let Some(row) = rows.get_mut(v.index)
                && let Ok(draft) = v.draft(cx)
            {
                *row = draft;
            }
            let mut data = v.raw_plugin_input(&rows, cx);
            let opts = self.draft.options.borrow();
            for (name, values) in &opts.params {
                for (key, value) in values {
                    data["params"][name][key] = value.clone();
                }
            }
            plugin_rules::apply(&mut data, &self.draft.effective());
            data["colors"] = json!(opts.colors);
            data.to_string()
        });
        let Ok(input) = input.or_else(|_| {
            if save {
                Ok(self.metadata_input.clone())
            } else {
                Err(())
            }
        }) else {
            self.message = tr("project_closed").into();
            cx.notify();
            return;
        };
        self.saving = save;
        let mut file = save.then(|| self.file.clone());
        self.busy = true;
        self.message = "QuickJS…".into();
        cx.notify();
        let task = cx.background_executor().spawn(async move {
            let result = if save {
                js_engine::run(&input, &source, &json!({"metadata":true}), plugins::measure)
            } else {
                preview_script(&input, &source).map(Value::String)
            };
            let written = if let Some(file) = file.as_mut()
                && result.is_ok()
            {
                let code = file
                    .original
                    .as_deref()
                    .filter(|v| v.replace("\r\n", "\n") == source)
                    .unwrap_or(&source)
                    .to_owned();
                let modified = file.original.as_deref() != Some(code.as_str());
                file.save(&code).map(|_| modified)
            } else {
                Ok(false)
            };
            (source, result, file, written)
        });
        cx.spawn_in(w, async move |weak, cx| {
            let (source, result, file, written) = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.busy = false;
                    this.saving = false;
                    this.message = match result {
                        Err(e) => {
                            if let Some(line) = js_syntax::error_line(&e)
                                .filter(|line| (*line as usize) <= source.lines().count())
                            {
                                this.code.update(cx, |field, cx| {
                                    let pos = Position::new(line, 0);
                                    if let Some(d) = field.diagnostics_mut() {
                                        d.clear();
                                        d.push(lsp_types::Diagnostic {
                                            range: lsp_types::Range {
                                                start: pos,
                                                end: Position::new(line, 1),
                                            },
                                            severity: Some(lsp_types::DiagnosticSeverity::ERROR),
                                            message: e.lines().next().unwrap_or("").into(),
                                            ..Default::default()
                                        });
                                    }
                                    field.set_cursor_position(pos, w, cx)
                                });
                            }
                            e
                        }
                        Ok(info) if save => match written {
                            Ok(modified) => {
                                this.file = file.expect("save has a script snapshot");
                                this.saved = source;
                                this.dirty = this.code.read(cx).value().to_string() != this.saved;
                                this.draft.refresh_script(&this.file.key, info, modified);
                                cx.refresh_windows();
                                format!("{} · {}", tr("saved"), this.file.key)
                            }
                            Err(e) => e.to_string(),
                        },
                        Ok(report) => report.as_str().unwrap_or_default().into(),
                    };
                    cx.notify()
                })
            });
        })
        .detach();
    }
}
impl Render for ScriptEditor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        w.set_window_title(&format!(
            "{}{} · JavaScript · VisualSubSync RS",
            self.file.key,
            if self.dirty { " •" } else { "" }
        ));
        let busy = self.busy;
        let can_save = !busy && self.dirty;
        let mut tools = bar()
            .flex_wrap()
            .p_2()
            .child(
                ui_button("new-js", cx)
                    .label(tr("js.new"))
                    .on_click(cx.listener(|this, _, w, cx| {
                        new_script(this.owner.clone(), this.draft.clone(), w, cx)
                    })),
            )
            .child(
                ui_button("save-js", cx)
                    .ghost()
                    .when(can_save, |b| b.primary())
                    .label(tr("save"))
                    .disabled(!can_save)
                    .on_click(cx.listener(|this, _, w, cx| this.run(true, w, cx))),
            )
            .child(
                ui_button("test-js", cx)
                    .label("Test")
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, w, cx| this.run(false, w, cx))),
            )
            .child(
                ui_button("find-js", cx)
                    .label(tr("find_and_replace"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.code.update(cx, |f, cx| f.open_search(true, cx))
                    })),
            )
            .child(
                ui_button("wrap-js", cx)
                    .label(tr("word_wrap"))
                    .tooltip("Alt+Z")
                    .indicate(self.wrap, cx)
                    .on_click(cx.listener(|this, _, w, cx| this.toggle_wrap(w, cx))),
            )
            .child(
                ui_button("api-js", cx)
                    .label(tr("api_reference"))
                    .indicate(self.api.is_some(), cx)
                    .on_click(cx.listener(|this, _, w, cx| {
                        if this.api.take().is_none() {
                            this.api = Some(cx.new(|cx| manual_editor(w, cx)));
                        } else {
                            this.code.update(cx, |field, cx| field.focus(w, cx));
                        }
                        cx.notify()
                    })),
            )
            .child(div().flex_1());
        if let Some(original) = self.file.original.clone() {
            tools = tools.child(
                ui_button("restore-js", cx)
                    .label(tr("restore_default"))
                    .disabled(busy || (!self.file.modified() && !self.dirty))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        let code = this.code.clone();
                        let original = original.clone();
                        w.open_alert_dialog(cx, move |a, _, cx| {
                            let code = code.clone();
                            let original = original.replace("\r\n", "\n");
                            a.centered()
                                .confirm()
                                .title(commands::centered(tr("restore_default")))
                                .description(commands::centered(tr(
                                    "replace_the_editor_contents_save_to_remove_the",
                                )))
                                .footer(commands::footer(tr("yes"), Some(tr("cancel")), cx))
                                .on_ok(move |_, w, cx| {
                                    code.update(cx, |f, cx| f.replace_all(original.clone(), w, cx));
                                    true
                                })
                        });
                    })),
            );
        }
        let folder = self.file.path.parent().unwrap().to_owned();
        tools = tools.child(
            ui_button("folder-js", cx)
                .label(tr("plugins_folder"))
                .on_click(
                    cx.listener(move |_, _, _, cx| {
                        let editor = cx.weak_entity();
                        commands::open_folder(folder.clone(), cx, move |message, cx| {
                            let _ = editor.update(cx, |this, cx| {
                                this.message = message;
                                cx.notify();
                            });
                        });
                    }),
                ),
        );
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let m = &e.keystroke.modifiers;
                if m.alt && !m.control && !m.platform && !m.shift && e.keystroke.key == "z" {
                    cx.stop_propagation();
                    w.prevent_default();
                    this.toggle_wrap(w, cx);
                } else if (e.keystroke.modifiers.control || e.keystroke.modifiers.platform)
                    && e.keystroke.key == "s"
                {
                    cx.stop_propagation();
                    if this.dirty && !this.busy {
                        this.run(true, w, cx)
                    }
                }
            }))
            .child(tools)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(Code::new(&self.code).h(relative(1.)).disabled(busy)),
                    )
                    .when_some(self.api.as_ref(), |row, api| {
                        row.child(
                            div()
                                .flex_none()
                                .w(relative(0.43))
                                .h_full()
                                .border_l_1()
                                .border_color(cx.theme().border)
                                .child(Code::new(api).readonly(true).h_full()),
                        )
                    }),
            )
            .child(
                div()
                    .id("js-output")
                    .overflow_y_scroll()
                    .min_h(px(40.))
                    .max_h(px(165.))
                    .p_2()
                    .text_sm()
                    .child(if self.message.is_empty() {
                        tr("test_runs_on_a_copy_of_the_subtitles")
                            .to_owned()
                    } else {
                        self.message.clone()
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::preview_script;
    use serde_json::json;
    #[test]
    fn preview_checks_fixes_and_actions() {
        let input=json!({"rows":[[100,200,"test","Anna","Default"]],"refs":[[],[]],"offsets":[0,0,0],"selected":[0],"params":{},"rules":{},"video":{}}).to_string();
        let out=preview_script(&input,"var VSSPlugin={Name:'demo',HasError(s){return s.Actor},FixError(s){s.Actor='Jan';s.Text='fixed'}}").unwrap();
        assert!(
            out.contains("Anna") && out.contains("Jan") && out.contains("fixed"),
            "{out}"
        );
        let out=preview_script(&input,"var a={onExecute(){VSSCore.GetFirst().Text='ok'}}; VSSCore.RegisterJavascriptAction('a','Demo','')").unwrap();
        assert!(out.contains("ok"), "{out}");
    }
}
