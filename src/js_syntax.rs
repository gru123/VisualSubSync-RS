use tree_sitter::{Parser, Tree};

pub fn parse(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_javascript::LANGUAGE.into())
        .ok()?;
    parser.parse(source, None)
}

// Only match punctuation tokens. Parentheses inside strings, regexes and comments
// have no individual syntax node, and cannot steal a match from enclosing code.
pub fn pair(tree: &Tree, cursor: usize) -> Option<[usize; 2]> {
    let root = tree.root_node();
    for at in [cursor, cursor.saturating_sub(1)] {
        let Some(token) = root.descendant_for_byte_range(at, at + 1) else {
            continue;
        };
        if !matches!(token.kind(), "(" | ")" | "[" | "]" | "{" | "}") {
            continue;
        }
        let parent = token.parent()?;
        let left = parent.child(0)?;
        let right = parent.child(parent.child_count().checked_sub(1)?)?;
        if (token == left || token == right)
            && !left.is_missing()
            && !right.is_missing()
            && matches!(
                (left.kind(), right.kind()),
                ("(", ")") | ("[", "]") | ("{", "}")
            )
        {
            return Some([left.start_byte(), right.start_byte()]);
        }
    }
    None
}

pub fn error_line(error: &str) -> Option<u32> {
    let (_, location) = error.split_once("eval_script:")?;
    location
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse::<u32>()
        .ok()?
        .checked_sub(1)
}

#[test]
fn punctuation() {
    let source = "f(')', /* ) */ [1,2])";
    let tree = parse(source).unwrap();
    assert_eq!(pair(&tree, 1), Some([1, source.len() - 1]));
    assert_eq!(pair(&tree, source.len()), Some([1, source.len() - 1]));
    assert_eq!(pair(&tree, 3), None);
    assert_eq!(pair(&tree, 10), None);
    assert_eq!(pair(&tree, 15), Some([15, 19]));
    assert_eq!(error_line("at eval_script:12:8"), Some(11));
}

// Search direct declarations in each enclosing scope, innermost first.
pub fn definition(source: &str, offset: usize) -> Option<[std::ops::Range<usize>; 2]> {
    let tree = parse(source)?;
    let root = tree.root_node();
    let token = [offset, offset.saturating_sub(1)]
        .into_iter()
        .filter_map(|at| root.descendant_for_byte_range(at, at + 1))
        .find(|n| matches!(n.kind(), "identifier" | "property_identifier"))?;
    let name = &source[token.byte_range()];
    let property = token.kind() == "property_identifier";
    if property {
        let member = token.parent()?;
        let object = member.child_by_field_name("object")?;
        if &source[object.byte_range()] != "this" {
            return None;
        }
    }
    let mut scope = token;
    while let Some(parent) = scope.parent() {
        scope = parent;
        let mut cursor = parent.walk();
        let children = parent.named_children(&mut cursor);
        let mut candidates = Vec::new();
        match parent.kind() {
            "program" | "statement_block" if !property => {
                for item in children {
                    match item.kind() {
                        "function_declaration"
                        | "class_declaration"
                        | "generator_function_declaration" => {
                            candidates.extend(item.child_by_field_name("name"))
                        }
                        "variable_declaration" | "lexical_declaration" => {
                            let mut c = item.walk();
                            candidates.extend(
                                item.named_children(&mut c)
                                    .filter_map(|n| n.child_by_field_name("name")),
                            );
                        }
                        _ => (),
                    }
                }
            }
            "function_declaration"
            | "function_expression"
            | "arrow_function"
            | "method_definition"
                if !property =>
            {
                candidates.extend(parent.child_by_field_name("parameter"));
                if let Some(params) = parent.child_by_field_name("parameters") {
                    candidates.extend(params.named_children(&mut params.walk()));
                }
            }
            "object" | "class_body" if property => {
                candidates.extend(children.filter_map(|item| {
                    item.child_by_field_name("key")
                        .or_else(|| item.child_by_field_name("name"))
                }));
            }
            _ => (),
        }
        if let Some(target) = candidates
            .into_iter()
            .find(|n| &source[n.byte_range()] == name)
        {
            return Some([token.byte_range(), target.byte_range()]);
        }
    }
    None
}

#[test]
fn local_definition() {
    let s = "let x=1; function f(x){return x;} f(x)";
    assert_eq!(definition(s, 30).unwrap()[1], 20..21);
    assert_eq!(definition(s, 34).unwrap()[1], 18..19);
    assert_eq!(definition(s, 36).unwrap()[1], 4..5);
    let s = "var p={check:function(){this.check()}}";
    assert_eq!(definition(s, 30).unwrap()[1], 7..12);
}

pub fn toggle_comments(text: &str, range: std::ops::Range<usize>) -> (usize, usize, String, bool) {
    let start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let last = if range.end > range.start && text[..range.end].ends_with('\n') {
        range.end - 1
    } else {
        range.end
    };
    let end = text[last..].find('\n').map_or(text.len(), |i| last + i);
    let old = &text[start..end];
    let nonempty = !old.trim().is_empty();
    let remove = old
        .split('\n')
        .filter(|l| !l.trim().is_empty())
        .all(|l| l.trim_start().starts_with("//"))
        && nonempty;
    let new = old
        .split('\n')
        .map(|line| {
            let body = line.trim_start();
            let indent = &line[..line.len() - body.len()];
            if body.is_empty() && nonempty {
                return line.to_string();
            }
            if remove {
                let rest = &body[2..];
                format!("{indent}{}", rest.strip_prefix(' ').unwrap_or(rest))
            } else {
                format!("{indent}// {body}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    (start, end, new, remove)
}
#[test]
fn comment_selection() {
    let text = "  ż();\n\n  b();\nc();";
    let end = text.find("c();").unwrap();
    let (a, b, marked, remove) = toggle_comments(text, 2..end);
    assert_eq!((a, b, remove), (0, end - 1, false));
    assert_eq!(marked, "  // ż();\n\n  // b();");
    let (_, _, restored, remove) = toggle_comments(&marked, 0..marked.len());
    assert!(remove);
    assert_eq!(restored, &text[..end - 1]);
    assert_eq!(toggle_comments(text, end..end).2, "// c();");
}

pub fn api_group(object: &str) -> Option<&'static str> {
    Some(match object {
        "VSSRS" => "VSSRS",
        "VSSCore" => "VSSCore",
        "SceneChange" => "SceneChange",
        "VSSRS.Video" => "VSSRS.Video",
        "VSSPlugin" | "this" => "VSSPlugin",
        "CurrentSub" | "PreviousSub" | "NextSub" | "sub" | "Sub" | "current" | "previous"
        | "next" | "s" | "currentSub" | "previousSub" | "nextSub" => "CurrentSub",
        x if x.starts_with("this.Param") || x.starts_with("VSSPlugin.Param") => "Parameters",
        _ => return None,
    })
}

pub fn api_members<'a>(manual: &'a str, group: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let mut lines = manual.lines();
    lines.find(|line| *line == group);
    lines
        .take_while(|line| !line.trim().is_empty())
        .filter_map(|line| line.split_once(" — "))
}

fn section_intro<'a>(manual: &'a str, group: &str) -> Option<&'a str> {
    let mut lines = manual.lines();
    lines.find(|line| *line == group)?;
    lines.next()?.strip_prefix("> ")
}

pub fn api_hover(
    source: &str,
    offset: usize,
    manual: &str,
) -> Option<(std::ops::Range<usize>, String)> {
    let tree = parse(source)?;
    let token = tree
        .root_node()
        .descendant_for_byte_range(offset, offset + 1)?;
    let name = &source[token.byte_range()];
    let tip = |sig: &str, desc: &str| Some((token.byte_range(), format!("{sig} — {desc}")));
    let group = match token.kind() {
        "identifier" if matches!(name, "LoadScript" | "ScriptLog") => "Global",
        "identifier"
            if matches!(
                name,
                "VSSPlugin"
                    | "VSSCore"
                    | "SceneChange"
                    | "VSSRS"
                    | "CurrentSub"
                    | "NextSub"
                    | "PreviousSub"
            ) =>
        {
            return tip(name, section_intro(manual, api_group(name)?)?);
        }
        "property_identifier" => {
            let parent = token.parent()?;
            if matches!(parent.kind(), "pair" | "method_definition") {
                let object = parent.parent()?;
                let binding = object.parent()?;
                if name == "onExecute" {
                    "Actions"
                } else if binding.kind() == "pair"
                    && source[binding.child_by_field_name("key")?.byte_range()].starts_with("Param")
                {
                    "Parameters"
                } else {
                    let field = match binding.kind() {
                        "assignment_expression" => "left",
                        "variable_declarator" => "name",
                        _ => return None,
                    };
                    if &source[binding.child_by_field_name(field)?.byte_range()] != "VSSPlugin" {
                        return None;
                    }
                    "VSSPlugin"
                }
            } else {
                let obj = parent.child_by_field_name("object")?;
                api_group(&source[obj.byte_range()])?
            }
        }
        _ => return None,
    };
    if group == "VSSPlugin" && name.starts_with("Param") {
        return tip(name, section_intro(manual, "Parameters")?);
    }
    let (signature, desc) =
        api_members(manual, group).find(|(sig, _)| sig.split('(').next() == Some(name))?;
    tip(signature, desc)
}
pub fn api_manual(language: crate::i18n::Language) -> &'static str {
    use crate::i18n::Language;
    match language {
        Language::De => include_str!("../jsplugin/API.de.txt"),
        Language::El => include_str!("../jsplugin/API.el.txt"),
        Language::ZhHans => include_str!("../jsplugin/API.zh-Hans.txt"),
        Language::ZhHant => include_str!("../jsplugin/API.zh-Hant.txt"),
        Language::Ja => include_str!("../jsplugin/API.ja.txt"),
        Language::Ko => include_str!("../jsplugin/API.ko.txt"),
        Language::Uk => include_str!("../jsplugin/API.uk.txt"),
        Language::En => include_str!("../jsplugin/API.en.txt"),
        Language::Pl => include_str!("../jsplugin/API.pl.txt"),
        Language::Fr => include_str!("../jsplugin/API.fr.txt"),
        Language::It => include_str!("../jsplugin/API.it.txt"),
        Language::EsEs => include_str!("../jsplugin/API.es-ES.txt"),
        Language::Es419 => include_str!("../jsplugin/API.es-419.txt"),
    }
}

#[cfg(test)]
fn manuals() -> impl Iterator<Item = &'static str> {
    crate::i18n::LANGUAGES.iter().map(|&(lang, _)| api_manual(lang))
}

#[test]
fn api_tooltips() {
    for doc in manuals() {
        for expr in [
            "VSSPlugin.Languages",
            "VSSPlugin.ExcludedLanguages",
            "VSSPlugin.ConflictsWith",
            "VSSCore.GetNext",
            "SceneChange.GetNext",
            "VSSRS.Video.DurationMs",
            "s.Actor",
            "ScriptLog",
        ] {
            assert!(api_hover(expr, expr.len() - 1, doc).is_some(), "{expr}");
        }
        for expr in ["// s.Actor", "'s.Actor'", "other.Actor"] {
            assert!(api_hover(expr, expr.len() - 2, doc).is_none());
        }
    }
}

#[test]
fn api_windows_manual_and_plugin_keys() {
    for manual in manuals() {
        let windows = manual.replace("\r\n", "\n").replace('\n', "\r\n");
        for (src, key) in [
            ("CurrentSub.Start", "Start"),
            ("nextSub.Text", "Text"),
            ("VSSPlugin = { HasError: function() {} }", "HasError"),
            ("var VSSPlugin = { FixError() {} };", "FixError"),
        ] {
            let at = src.find(key).unwrap();
            let (range, tip) = api_hover(src, at, &windows).expect(src);
            assert_eq!(&src[range], key);
            assert!(tip.starts_with(key));
        }
        assert!(api_hover("var other = { Name: 1 }", 14, &windows).is_none());
    }
}

#[test]
fn api_reference_matches_in_all_languages() {
    let en = include_str!("../jsplugin/API.en.txt");
    for group in [
        "VSSPlugin",
        "CurrentSub",
        "VSSRS",
        "VSSRS.Video",
        "VSSCore",
        "SceneChange",
        "Parameters",
        "Global",
        "Actions",
    ] {
        let signatures = |doc: &'static str| {
            api_members(doc, group)
                .map(|(sig, _)| sig)
                .collect::<Vec<_>>()
        };
        assert!(!signatures(en).is_empty());
        for doc in manuals() {
            assert_eq!(signatures(en), signatures(doc));
            assert!(section_intro(doc, group).is_some());
        }
    }
    for doc in manuals() {
        for expr in [
            "VSSPlugin",
            "CurrentSub",
            "VSSCore",
            "SceneChange",
            "VSSRS",
            "VSSRS.Video",
            "this.ParamDelay.Value",
            "VSSPlugin.Color",
        ] {
            let (_, tip) = api_hover(expr, expr.len() - 1, doc).expect(expr);
            assert!(tip.starts_with(&format!("{} — ", expr.rsplit('.').next().unwrap())));
        }
        let src = "VSSPlugin = {Description: 'a', ParamDelay: {Description: 'b'}}";
        let rule = api_hover(src, src.find("Description").unwrap(), doc).unwrap();
        let param = api_hover(src, src.rfind("Description").unwrap(), doc).unwrap();
        assert_ne!(rule.1, param.1);
    }
}
