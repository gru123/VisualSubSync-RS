// Baguette main.pas: IsPluginAllowedForProject, LangLineLeader, LangLineValue.
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub struct Profile {
    pub id: &'static str,
    pub label: &'static str,
    pub source: &'static str,
    replaces: &'static [&'static str],
}

impl Profile {
    pub fn replaces(&self, file: &str) -> bool {
        self.replaces.contains(&file)
    }

    pub fn select(&self, saved: &BTreeSet<String>) -> BTreeSet<String> {
        let mut selected = saved.clone();
        selected.retain(|file| !self.replaces(file));
        selected.insert(self.id.to_owned());
        selected
    }
}

pub const NETFLIX: Profile = Profile {
    id: "profile/netflix.js",
    label: "nf.timing",
    source: include_str!("netflix.js"),
    replaces: &[
        "anti_blink.js",
        "duration.js",
        "filter_inside.js",
        "flashing.js",
        "overlapping.js",
        "scene_change.js",
        "series_of_scene_changes.js",
        "series_of_fast_subtitles.js",
        "speed.js",
        "sticky_blank.js",
        "line.js",
        "too_long_line.js",
        "too_many_lines.js",
    ],
};

#[test]
fn profile_does_not_change_saved_plugins() {
    let saved = BTreeSet::from(
        [
            "duration.js",
            "tag.js",
            "user/duration.js",
            "general/action_extend.js",
        ]
        .map(String::from),
    );
    let active = NETFLIX.select(&saved);
    assert!(active.contains(NETFLIX.id) && !active.contains("duration.js"));
    assert!(active.contains("tag.js") && active.contains("user/duration.js"));
    assert!(active.contains("general/action_extend.js"));
    assert!(saved.contains("duration.js") && !saved.contains(NETFLIX.id));
    assert_eq!(NETFLIX.select(&BTreeSet::new()).len(), 1);
}

pub fn language(code: &str) -> &str {
    code.trim().split(['_', '-']).next().unwrap_or("")
}

pub type Metadata = std::collections::BTreeMap<String, Value>;
// Baguette main.pas, PluginOriginTag. Edition, not sole authorship.
// Match bundled IDs only, never unrelated user scripts with the same basename.
pub fn display_title(key: &str, name: &str) -> String {
    const SPIRIT: [&str; 14] = [
        "anti_blink.js",
        "case.js",
        "dialog.js",
        "filter_inside.js",
        "line.js",
        "overlapping.js",
        "scene_change.js",
        "series_of_fast_subtitles.js",
        "series_of_scene_changes.js",
        "spelling_common_errors_french.js",
        "speed.js",
        "sticky_blank.js",
        "tag.js",
        "typography.js",
    ];
    if SPIRIT.contains(&key) && !name.ends_with(" (Spirit)") {
        format!("{name} (Spirit)")
    } else {
        name.to_owned()
    }
}

#[test]
fn spirit_is_a_searchable_display_tag_only() {
    let names =
        ["case.js", "duration.js", "user/case.js"].map(|key| (key.to_owned(), key.to_owned()));
    let mut meta = Metadata::new();
    meta.insert("case.js".into(), json!({"name":"Case"}));
    assert_eq!(
        filter_plugins(&names, &meta, "spirit", 2),
        (vec![0], Some(0))
    );
    assert_eq!(display_title("case.js", "Case (Spirit)"), "Case (Spirit)");
    assert_eq!(meta["case.js"]["name"], "Case");
}

// Keep original indices so filtering never changes the plugin targeted by an edit.
pub fn filter_plugins(
    names: &[(String, String)],
    meta: &Metadata,
    query: &str,
    selected: usize,
) -> (Vec<usize>, Option<usize>) {
    let query = query.trim().to_lowercase();
    let visible = names
        .iter()
        .enumerate()
        .filter_map(|(i, (key, label))| {
            let name = meta
                .get(key)
                .and_then(|v| v["name"].as_str())
                .unwrap_or(label);
            (query.is_empty()
                || display_title(key, name).to_lowercase().contains(&query)
                || key.to_lowercase().contains(&query))
            .then_some(i)
        })
        .collect::<Vec<_>>();
    let current = visible
        .iter()
        .copied()
        .find(|&i| i == selected)
        .or_else(|| visible.first().copied());
    (visible, current)
}

#[test]
fn filter_preserves_file_identity() {
    let names = vec![
        ("first.js".into(), "First".into()),
        ("user/test.js".into(), "Test".into()),
        ("last.js".into(), "Last".into()),
    ];
    let meta = Metadata::from([("user/test.js".into(), json!({"name":"Żółty"}))]);
    assert_eq!(
        filter_plugins(&names, &meta, " ŻÓŁ ", 0),
        (vec![1], Some(1))
    );
    assert_eq!(
        filter_plugins(&names, &meta, "TEST.JS", 2),
        (vec![1], Some(1))
    );
    assert_eq!(
        filter_plugins(&names, &meta, "", 2),
        (vec![0, 1, 2], Some(2))
    );
    assert_eq!(filter_plugins(&names, &meta, "missing", 1), (vec![], None));
}

pub type Overrides = std::collections::BTreeMap<String, Scope>;
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum Scope {
    All,
    Only(BTreeSet<String>),
    Except(BTreeSet<String>),
}

pub fn codes<'a>(info: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    info[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

pub fn allowed(file: &str, lang: &str, info: &Value, choices: &Overrides) -> bool {
    match choices.get(file) {
        Some(Scope::All) => true,
        Some(Scope::Only(set)) => set.contains(lang),
        Some(Scope::Except(set)) => !set.contains(lang),
        None => {
            let mut include = codes(info, "languages").peekable();
            (include.peek().is_none() || include.any(|c| language(c) == lang))
                && !codes(info, "excluded").any(|c| language(c) == lang)
        }
    }
}

pub fn eligible(
    meta: &Metadata,
    active: &BTreeSet<String>,
    lang: &str,
    choices: &Overrides,
) -> BTreeSet<String> {
    active
        .iter()
        .filter(|k| {
            meta.get(*k)
                .is_some_and(|v| v.get("error").is_none() && allowed(k, lang, v, choices))
        })
        .cloned()
        .collect()
}

pub fn effective(
    meta: &Metadata,
    active: &BTreeSet<String>,
    lang: &str,
    choices: &Overrides,
) -> BTreeSet<String> {
    let set = eligible(meta, active, lang, choices);
    set.iter()
        .filter(|f| blocked(f, &set).is_none())
        .cloned()
        .collect()
}

pub fn clashes(meta: &Metadata, files: &BTreeSet<String>, key: &str) -> Vec<String> {
    let declares = |from: &str, to: &str| {
        meta.get(from).is_some_and(|v| {
            codes(v, "conflicts").any(|id| {
                id.eq_ignore_ascii_case(to)
                    || id.eq_ignore_ascii_case(to.strip_prefix("user/").unwrap_or(to))
            })
        })
    };
    files
        .iter()
        .filter(|f| f.as_str() != key && (declares(key, f) || declares(f, key)))
        .cloned()
        .collect()
}

pub fn conflict(meta: &Metadata, files: &BTreeSet<String>) -> Option<(String, String)> {
    files.iter().find_map(|k| {
        clashes(meta, files, k)
            .into_iter()
            .next()
            .map(|other| (k.clone(), other))
    })
}

pub fn compact(data: &Value) -> String {
    let mut data = Value::Object(
        data.as_object()
            .unwrap()
            .iter()
            .filter(|(k, _)| {
                !matches!(
                    k.as_str(),
                    "rows" | "deliveryRows" | "selected" | "speakers" | "cuts" | "refs"
                )
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    if let Some(rules) = data["rules"].as_object_mut() {
        rules.remove("NF");
    }
    for k in ["rows", "selected", "speakers", "cuts"] {
        data[k] = json!([]);
    }
    data["refs"] = json!([[], []]);
    data.to_string()
}

pub fn metadata(input: &str, source: &str, measure: fn(String) -> usize) -> Value {
    crate::js_engine::run(input, source, &json!({"metadata":true}), measure)
        .unwrap_or_else(|e| json!({"description":e,"error":true}))
}

// Keep saved ticks intact. In RS a legacy check may still be the user's only
// check for this issue, so suppress it only while its successor is enabled.
pub fn blocked(file: &str, active: &BTreeSet<String>) -> Option<&'static str> {
    let file = file
        .strip_prefix("user/")
        .unwrap_or(file)
        .to_ascii_lowercase();
    match file.as_str() {
        "too_long_line.js" | "too_many_lines.js" if active.contains("line.js") => {
            Some("already_checked_by_line")
        }
        "un-closed_tags.js" if active.contains("tag.js") => Some("already_checked_by_tag"),
        "flashing.js" if active.contains("scene_change.js") => {
            Some("already_checked_by_scene_change")
        }
        _ => None,
    }
}

pub const IT: &str = "ITASA - Row splitter";
pub const EL: &str = "Fansubbers.gr Greek typography";

pub fn line_overrides(lang: &str, active: &BTreeSet<String>, params: &Value) -> Value {
    let number = |name: &str, key: &str, default: i64| {
        let v = &params[name][key];
        v.as_i64()
            .or_else(|| v.as_str()?.parse().ok())
            .unwrap_or(default)
    };
    let max = match lang {
        "it" if active.contains("itasa_zplit_kickaha.js") => number(IT, "ParamMaxPerRiga", 45),
        "el" if active.contains("greek_typo.js") && number(EL, "ParamCheckLineLength", 1) != 0 => {
            number(EL, "ParamMaxCharsPerLine", 42)
        }
        _ => 0,
    };
    if max <= 0 {
        return Value::Null;
    }
    let mut values =
        json!({"ParamMode":1,"ParamMaxPerLine":max,"ParamStrictMaxPerLine":max,"ParamMaxLines":2});
    if lang == "it" {
        for key in [
            "ParamUnbalancedLinesRatio",
            "ParamNoNeedForTwoLines",
            "ParamDetectBadSplits",
        ] {
            values[key] = json!(0);
        }
        values["ParamLanguage"] = json!("none");
    }
    values
}

pub fn apply(data: &mut Value, active: &BTreeSet<String>) {
    // Include the selection in report snapshots so stale fixes cannot bypass a new lock.
    data["enabledPlugins"] = json!(active);
    let lang = data["language"].as_str().unwrap_or("");
    let values = line_overrides(lang, active, &data["params"]);
    if let Some(fields) = values.as_object() {
        for (k, v) in fields {
            data["params"]["Line"][k] = v.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scopes_and_conflicts_use_saved_file_ids() {
        let input = r#"{"rows":[],"refs":[[],[]],"offsets":[],"params":{},"selected":[]}"#;
        let script = r#"VSSPlugin={Name:"Example",Languages:["PL_pl","en"],ExcludedLanguages:["EN"],ConflictsWith:["SECOND.js"]};"#;
        let first = "user/first.js";
        let second = "user/second.js";
        let meta = Metadata::from([
            (first.into(), metadata(input, script, |_| 0)),
            (
                second.into(),
                metadata(input, "VSSPlugin={Name:'Second'}", |_| 0),
            ),
        ]);
        let active = BTreeSet::from([first.into(), second.into()]);
        let mut prefs = Overrides::new();
        let en = effective(&meta, &active, "en", &prefs);
        assert_eq!(en.len(), 1);
        assert!(conflict(&meta, &en).is_none());
        let pl = effective(&meta, &active, "pl", &prefs);
        assert_eq!(clashes(&meta, &pl, second), vec![first.to_string()]);
        assert_eq!(clashes(&meta, &pl, first), vec![second.to_string()]);
        prefs.insert(first.into(), Scope::All);
        assert_eq!(effective(&meta, &active, "fr", &prefs), active);
        let lang = BTreeSet::from(["fr".to_string()]);
        prefs.insert(first.into(), Scope::Only(lang.clone()));
        assert_eq!(effective(&meta, &active, "pl", &prefs), en);
        prefs.insert(first.into(), Scope::Except(lang));
        let stored = serde_json::to_string(&prefs).unwrap();
        let loaded: Overrides = serde_json::from_str(&stored).unwrap();
        assert_eq!(effective(&meta, &active, "fr", &loaded), en);
        assert_eq!(effective(&meta, &active, "en", &loaded), active);
        for props in [
            "Languages:'pl'",
            "ConflictsWith:[3]",
            "ExcludedLanguages:['']",
        ] {
            let bad = metadata(input, &format!("VSSPlugin={{{props}}}"), |_| 0);
            assert_eq!(bad["error"], true);
        }
    }

    #[test]
    fn languages_and_duplicates() {
        let active = BTreeSet::from([
            "tag.js".to_string(),
            "line.js".into(),
            "scene_change.js".into(),
        ]);
        for (file, allowed) in [
            ("typography.js", "fr en"),
            ("itasa_typos_kickaha.js", "it"),
            ("itasa_zplit_kickaha.js", "it"),
            ("greek_typo.js", "el"),
            ("style_french.js", "fr"),
            ("tu_vous_french.js", "fr"),
            ("spelling_common_errors_french.js", "fr"),
        ] {
            let src = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("jsplugin")
                    .join(file),
            )
            .unwrap();
            let input = json!({"rows":[],"refs":[[],[]],"offsets":[],"selected":[],"params":{},"libs":{
                "common.js":include_str!("../jsplugin/common/common.js"),"itasa.js":include_str!("../jsplugin/common/itasa.js"),"tools.js":include_str!("../jsplugin/common/tools.js"),"difflib.js":include_str!("../jsplugin/common/difflib.js")}});
            let meta = metadata(&input.to_string(), &src, |_| 0);
            assert!(meta.get("error").is_none(), "{file}: {meta}");
            for code in ["pl_PL", "en-US", "fr", "el_GR", "it_IT", "de_DE"] {
                let lang = language(code);
                assert_eq!(
                    super::allowed(file, lang, &meta, &Overrides::new()),
                    allowed.split_whitespace().any(|s| s == lang),
                    "{file} {code}"
                );
            }
        }
        for f in [
            "too_long_line.js",
            "too_many_lines.js",
            "flashing.js",
            "un-closed_tags.js",
        ] {
            assert!(blocked(f, &active).is_some());
            assert!(blocked(f, &BTreeSet::new()).is_none());
        }
        for f in ["case.js", "dialog.js", "general/action_itasa.js", "line.js"] {
            assert!(blocked(f, &active).is_none());
        }
    }

    #[test]
    fn line_script_uses_language_limits_without_changing_preferences() {
        let active = BTreeSet::from([
            "greek_typo.js".to_string(),
            "itasa_zplit_kickaha.js".into(),
            "line.js".into(),
        ]);
        let base = json!({
            "rows":[[100,2000,"abcdef".repeat(7),"","Default"]], "refs":[[],[]],
            "offsets":[80,80,500], "selected":[0],"cuts":[],
            "params":{"Line":{"ParamMaxPerLine":37,"ParamStrictMaxPerLine":40}},
            "libs":{"common.js":include_str!("../jsplugin/common/common.js")}
        });
        for (lang, limit, expected) in [("pl", 37, 1), ("it", 45, 0), ("el", 42, 0), ("el", 41, 1)]
        {
            let mut input = base.clone();
            input["language"] = json!(lang);
            input["params"][EL]["ParamMaxCharsPerLine"] = json!(limit);
            apply(&mut input, &active);
            let result = crate::js_engine::run(
                &input.to_string(),
                include_str!("../jsplugin/line.js"),
                &json!({}),
                |_| 0,
            )
            .unwrap();
            assert_eq!(
                result["hits"].as_array().unwrap().len(),
                expected,
                "{lang} {limit}"
            );
        }
    }

    #[test]
    fn temporary_line_limits() {
        let active = BTreeSet::from(["greek_typo.js".to_string(), "itasa_zplit_kickaha.js".into()]);
        let mut params = json!({});
        assert_eq!(
            line_overrides("el", &active, &params)["ParamMaxPerLine"],
            42
        );
        assert_eq!(
            line_overrides("it", &active, &params)["ParamMaxPerLine"],
            45
        );
        params[IT]["ParamMaxPerRiga"] = json!(38);
        params[EL]["ParamMaxCharsPerLine"] = json!(40);
        let it = line_overrides("it", &active, &params);
        assert_eq!(it["ParamStrictMaxPerLine"], 38);
        assert_eq!(it["ParamLanguage"], "none");
        let el = line_overrides("el", &active, &params);
        assert_eq!(el["ParamMaxPerLine"], 40);
        assert!(el.get("ParamLanguage").is_none());
        params[EL]["ParamCheckLineLength"] = json!(0);
        assert!(line_overrides("el", &active, &params).is_null());
        assert!(line_overrides("it", &BTreeSet::new(), &params).is_null());
        assert!(line_overrides("pl", &active, &params).is_null());
    }
}

pub fn parameter_label(key: &str, polish: bool) -> String {
    let name = key
        .strip_prefix("Param")
        .filter(|s| !s.is_empty())
        .unwrap_or(key);
    for row in include_str!("plugin_labels.tsv").lines() {
        let mut fields = row.split('\t');
        if fields.next() == Some(name) {
            return fields.nth(polish as usize).unwrap_or(name).into();
        }
    }
    // Fall back to word boundaries in third-party parameter names.
    let mut label = String::new();
    let mut chars = name.chars().peekable();
    let mut prev = ' ';
    while let Some(c) = chars.next() {
        if c == '_' || c == '-' {
            prev = ' ';
            continue;
        }
        let upper = c.is_uppercase();
        let boundary = prev == ' '
            || c.is_numeric() != prev.is_numeric()
            || (upper && (prev.is_lowercase() || chars.peek().is_some_and(|c| c.is_lowercase())));
        if !label.is_empty() && boundary {
            label.push(' ');
        }
        if upper && prev.is_lowercase() && chars.peek().is_some_and(|c| c.is_lowercase()) {
            label.extend(c.to_lowercase());
        } else {
            label.push(c);
        }
        prev = c;
    }
    if label.is_empty() { key.into() } else { label }
}

pub type Choices = [Option<usize>; 4];
pub fn preset(n: usize) -> Choices {
    [Some(n.min(1)), Some(n), Some(n.min(1)), Some(n)]
}
#[cfg(test)]
pub fn preset_index(values: Choices) -> usize {
    (0..3).find(|&n| preset(n) == values).unwrap_or(3)
}

pub fn restrictions(
    info: &Value,
    choice: Option<&Scope>,
    all: &str,
    except: &str,
    none: &str,
) -> String {
    let join = |codes: &BTreeSet<String>| codes.iter().cloned().collect::<Vec<_>>().join(", ");
    match choice {
        Some(Scope::All) => all.into(),
        Some(Scope::Only(set)) => {
            if set.is_empty() {
                none.into()
            } else {
                join(set)
            }
        }
        Some(Scope::Except(set)) => {
            if set.is_empty() {
                all.into()
            } else {
                format!("{all} {except} {}", join(set))
            }
        }
        None => {
            let set = |field| {
                codes(info, field)
                    .map(|s| language(s).to_owned())
                    .collect::<BTreeSet<_>>()
            };
            let include = set("languages");
            let exclude = set("excluded");
            let effective = if include.is_empty() {
                Scope::Except(exclude)
            } else {
                Scope::Only(include.difference(&exclude).cloned().collect())
            };
            restrictions(info, Some(&effective), all, except, none)
        }
    }
}

#[test]
fn preset_and_language_summaries() {
    for mode in 0..3 {
        let mut values = preset(mode);
        assert_eq!(preset_index(values), mode);
        values[2] = Some(1 - values[2].unwrap());
        assert_eq!(preset_index(values), 3);
    }
    assert_eq!(preset_index([None; 4]), 3);
    let meta = json!({"languages":["pl_PL","en"],"excluded":["en"]});
    assert_eq!(restrictions(&meta, None, "all", "except", "none"), "pl");
    assert_eq!(
        restrictions(&meta, Some(&Scope::All), "all", "except", "none"),
        "all"
    );
    assert_eq!(
        restrictions(
            &meta,
            Some(&Scope::Only(BTreeSet::new())),
            "all",
            "except",
            "none"
        ),
        "none"
    );
    assert_eq!(
        parameter_label("ParamInterval2Subs", false),
        "Interval for 2 subtitles"
    );
    assert_eq!(
        parameter_label("ParamInterval2Subs", true),
        "Odstęp dla 2 napisów"
    );
    assert_eq!(
        parameter_label("ParamCustomCPSLimit", false),
        "Custom CPS Limit"
    );
}
