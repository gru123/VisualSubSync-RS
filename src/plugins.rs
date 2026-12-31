use super::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Scripts = BTreeMap<String, String>;
pub(super) fn originals() -> Scripts {
    let mut list = Scripts::new();
    macro_rules! bundled {
        ($($path:literal),*) => { $(list.insert($path.to_owned(),include_str!(concat!("../jsplugin/",$path)).to_owned());)* };
    }
    bundled!(
        "anti_blink.js",
        "case.js",
        "common_errors.js",
        "dialog.js",
        "duration.js",
        "filter_inside.js",
        "flashing.js",
        "general/action_frame_adjustment.js",
        "general/action_itasa.js",
        "general/action_nixxo.js",
        "general/action_resync.js",
        "general/action_split_at_cursor.js",
        "general/action_text_tools.js",
        "general/action_extend.js",
        "general/action_move_to_audio_cursor.js",
        "general/action_quick_stats.js",
        "greek_typo.js",
        "itasa_typos_kickaha.js",
        "itasa_zplit_kickaha.js",
        "line.js",
        "overlapping.js",
        "safe_merge.js",
        "scene_change.js",
        "series_of_fast_subtitles.js",
        "series_of_scene_changes.js",
        "speed.js",
        "spelling_common_errors_french.js",
        "sticky_blank.js",
        "style_french.js",
        "tag.js",
        "too_long_line.js",
        "too_many_lines.js",
        "tu_vous_french.js",
        "typography.js",
        "un-closed_tags.js",
        "vo_timing.js"
    );
    list
}
pub fn scripts() -> (Scripts, BTreeSet<String>) {
    let mut local_files = BTreeSet::new();
    let root = speakers::home().join("jsplugin");
    let mut list = originals();
    for (name, code) in &mut list {
        if let Ok(Some(local)) = script_file::read(&root.join(name)) {
            local_files.insert(name.clone());
            *code = local;
        }
    }
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".js")
            && !list.contains_key(&name)
            && let Ok(Some(code)) = script_file::read(&entry.path())
        {
            list.insert(format!("user/{name}"), code);
        }
    }
    (list, local_files)
}
pub fn labels(sources: &Scripts) -> Vec<(String, String)> {
    let mut list = Vec::new();
    for (name, src) in sources {
        let label = src
            .lines()
            .find_map(|line| {
                let (field, value) = line.trim().split_once(':')?;
                if field.trim() != "Name" {
                    return None;
                }
                let raw = value.trim();
                let quote = raw.chars().next()?;
                if !matches!(quote, '\'' | '"') {
                    return None;
                }
                Some(
                    raw[1..]
                        .split(quote)
                        .next()?
                        .chars()
                        .take(55)
                        .collect::<String>(),
                )
            })
            .unwrap_or_else(|| {
                name.trim_start_matches("general/action_")
                    .trim_end_matches(".js")
                    .replace('_', " ")
            });
        list.push((name.clone(), label));
    }
    list.sort_by_key(|(name, label)| (name.starts_with("general/"), label.to_lowercase()));
    list
}

pub fn defaults() -> BTreeSet<String> {
    [
        "vo_timing.js",
        "series_of_fast_subtitles.js",
        "series_of_scene_changes.js",
        "safe_merge.js",
        "un-closed_tags.js",
        "general/action_quick_stats.js",
        "general/action_extend.js",
        "general/action_frame_adjustment.js",
        "general/action_move_to_audio_cursor.js",
        "general/action_split_at_cursor.js",
        "general/action_text_tools.js",
    ]
    .map(String::from)
    .into()
}
fn track(rows: &[Cue]) -> Value {
    Value::Array(
        rows.iter()
            .map(|Cue(a, b, t, event)| {
                json!([
                    a,
                    b,
                    t,
                    event.as_ref().map(|e| e.actor.as_str()).unwrap_or(""),
                    event.as_ref().map(|e| e.style.as_str()).unwrap_or("")
                ])
            })
            .collect(),
    )
}
pub(super) fn measure(text: String) -> usize {
    #[cfg(windows)]
    if let Some(px) = pixel_width::script_width(&text) {
        return px;
    }
    text.chars().count() * 12
}
struct Entry {
    color: u32,
    plugin: String,
    label: String,
    line: Option<usize>,
    request: Value,
}
fn scan(scripts: &Scripts, input: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (plugin, source) in scripts {
        let color = std::cell::Cell::new(0xff7555);
        let mut add = |label: String, line, request| {
            entries.push(Entry {
                color: color.get(),
                plugin: plugin.clone(),
                label,
                line,
                request,
            })
        };
        match js_engine::run(input, source, &json!({}), measure) {
            Err(e) => add(format!("{plugin} · {e}"), None, Value::Null),
            Ok(result) => {
                color.set(result["color"].as_u64().unwrap_or(0x659cd7) as u32 & 0xffffff);
                for a in result["actions"].as_array().into_iter().flatten() {
                    if let (Some(label), Some(id)) = (a["label"].as_str(), a["id"].as_str()) {
                        add(label.to_string(), None, json!({"action":id}));
                    }
                }
                for h in result["hits"].as_array().into_iter().flatten() {
                    if let (Some(i), Some(label)) = (h["i"].as_u64(), h["label"].as_str()) {
                        add(
                            label.to_owned(),
                            Some(i as usize),
                            if h["fix"] == true {
                                json!({"fix":i})
                            } else {
                                Value::Null
                            },
                        );
                    }
                }
                for log in result["logs"].as_array().into_iter().flatten() {
                    add(log.as_str().unwrap_or("").to_string(), None, Value::Null)
                }
            }
        }
    }

    entries
}
impl Editor {
    fn selected_plugins(&self) -> BTreeSet<String> {
        if self.prefs.rules.netflix {
            plugin_rules::NETFLIX.select(&self.prefs.plugins)
        } else {
            self.prefs.plugins.clone()
        }
    }

    pub(super) fn plugin_input(&self, rows: &[Cue], cx: &App) -> String {
        let mut data = self.raw_plugin_input(rows, cx);
        if let Some(forced) = self.nav.search.delivery {
            data["deliveryRows"] = json!(
                wave_track::Track(Some(forced))
                    .rows(rows)
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>()
            );
        }
        data["enabledPlugins"] = json!(self.selected_plugins());
        if let Some(nf) = self.prefs.rules.timing(self.streams.fps.map(|r| r.ratio())) {
            let (cuts, visible) = self.scenes.plugin_data();
            let guide = self.prefs.rules.guide(self.prefs.dictionary.code);
            let limits = self.prefs.rules.limits(self.prefs.dictionary.code);
            let max = limits.max;
            data["rules"]["LineLimit"] = json!(limits.line);
            data["rules"]["Guide"] = json!(guide.map(|g| g.code));
            data["rules"]["SDH"] = json!(self.prefs.rules.nf_sdh);
            data["rules"]["Children"] = json!(self.prefs.rules.nf_children);
            let delivery = self.nav.search.delivery;
            let shown = |r: &Cue| delivery.is_none_or(|f| r.delivery().includes(f));
            data["rules"]["Delivery"] = json!(delivery);
            data["rules"]["NF"] = Value::Array(rows.iter().enumerate().map(|(i, row)| {
                if !shown(row) { return json!({"skip":true}); }
                let (a, b) = (row.0, row.1);
                let next = metrics::next_start(rows, i, delivery);
                let text = metrics::clean(&row.2, if guide.is_some() { 0 } else { self.prefs.ignore });
                let (cps, longest) = guide.map_or_else(|| (
                    metrics::cps(rows, i, self.prefs.ignore, delivery),
                    text.lines().map(|line| line.encode_utf16().count()).max().unwrap_or(0) as f64
                ), |g| g.measure(&text, b-a));
                let (ellipsis, dual) = guide.map_or((false,false), |g| g.style(&text));
                let stop = next.filter(|_| visible).and_then(|n| nf.close_gap(a, b, n, cuts, max));
                json!({
                    "gap":next.is_some_and(|n| nf.gap_warning(n as i64 - b as i64)),
                    "short":nf.too_short(b - a, guide.is_some_and(|g| g.code == "ja")), "stop":stop,
                    "startCut":visible && nf.near_cut(cuts, a, false),
                    "endCut":visible && nf.near_cut(cuts, b, true),
                    "lines":text.lines().count(), "longest":longest,
                    "cps":cps, "ellipsis":ellipsis, "dual":dual
                })
            }).collect());
        }
        data["pluginLanguages"] = json!(self.prefs.js.languages);
        data.to_string()
    }
    pub(super) fn raw_plugin_input(&self, rows: &[Cue], cx: &App) -> Value {
        let sel = self.text.read(cx).selected_range();
        let text = self.text.read(cx).value();
        let length = |t: &str| t.replace('\n', "\r\n").encode_utf16().count();
        let text_range = [
            length(text.get(..sel.start).unwrap_or("")),
            length(text.get(sel).unwrap_or("")),
        ];
        let r = &self.prefs.rules;
        let limits = r.limits(self.prefs.dictionary.code);
        let japanese = r
            .guide(self.prefs.dictionary.code)
            .is_some_and(|g| g.code == "ja");
        let fps = self.streams.fps;
        let ratio = fps.map(|f| f.ratio());
        let refs = self
            .references
            .each_ref()
            .map(|r| track(r.as_ref().map_or(&[], |v| v.rows.as_slice())));
        let mut params = json!({
            "Duration":{"Enabled":self.prefs.plugins.contains("duration.js"),"ParamStrictMaxDuration":5000},
            "Speed":{"Enabled":self.prefs.plugins.contains("speed.js"),"ParamIgnoreLinesOf":0,"ParamMode":1,"ParamMinRsLevel":1,"ParamMinCps":4},
            "Filter inside":{"Enabled":self.prefs.plugins.contains("filter_inside.js")},
            "ITASA - Row splitter":{"ParamMaxPerRiga":45,"ParamMinPerRiga":40,"ParamMaxSbilancia":15}
        });
        plugin_params::apply(
            &mut params,
            &self.prefs.external_params,
            &self.prefs.js.params,
        );
        let (cuts, visible) = self.scenes.plugin_data();
        json!({
            "speakers": self.voices.plugin_turns(),"format":self.subtitle_ext(),"actors":true,
            "rows":track(rows),"refs":refs,"active":self.index,"selected":self.selection.targets(self.index),
            "textRange":text_range,"range":self.timeline.selection,"cursor":self.timeline.cursor.unwrap_or(self.tc),"locked":self.nav.mode.locked(),
            "cuts":cuts,"visible":visible,"offsets":wave_mouse::offsets_ms(self.prefs.sc_offsets,self.prefs.sc_frames,ratio),
            "language":plugin_rules::language(self.prefs.dictionary.code),
            "video":{"HasVideo":self.streams.video,"Width":self.streams.width,"Height":self.streams.height,"Codec":self.streams.video_codec,
                "AudioTracks":self.streams.audio.iter().map(|a|json!({"Label":a.label,"Codec":a.codec,"Center":a.center,"Channels":a.channels})).collect::<Vec<_>>(),"DurationMs":self.streams.duration_ms,"Fps":fps.map(|f|f.value()),"FpsRatio":ratio,
                "AspectRatio":self.streams.aspect,"TenBit":self.streams.video_10bit,"AudioTrack":self.track+1,
                "Channels":self.streams.audio.get(self.track).and_then(|a|a.channels)},
            "rules":{"MinimumBlank":r.gap_ms(ratio),"MinimumDuration":r.timing(ratio).map_or(r.min_ms, |nf| nf.minimum_ms(japanese)),"MaximumDuration":limits.max,"CpsTarget":limits.cps,"RsTargetIndex":3,"RsTargetX100":if self.prefs.js.rs23{2300}else{2000}},
            "colors":self.prefs.js.colors,"params":params,"libs":{"common.js":include_str!("../jsplugin/common/common.js"),"tools.js":include_str!("../jsplugin/common/tools.js"),
                "itasa.js":include_str!("../jsplugin/common/itasa.js"),"difflib.js":include_str!("../jsplugin/common/difflib.js")}
        })
    }
    fn same_input(&self, input: &str, cx: &App) -> bool {
        if self.rows.is_empty() {
            return false;
        }
        let Ok(draft) = self.draft(cx) else {
            return false;
        };
        let mut rows = self.rows.clone();
        rows[self.index] = draft;
        self.plugin_input(&rows, cx) == input
    }
    pub(super) fn refresh_report(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(report) = self.nav.report.upgrade() else {
            return;
        };
        if self.rows.is_empty() {
            report.borrow_mut().replace(ReportView::default());
            w.refresh();
        } else {
            self.check_plugins(w, cx);
        }
    }

    pub fn check_plugins(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.rows.is_empty() || self.nav.checking_js {
            return;
        }
        let selected = self.selected_plugins();
        let lang = plugin_rules::language(self.prefs.dictionary.code);
        let choices = self.prefs.js.languages.clone();
        if selected.is_empty() {
            self.message = tr("enable_plugins_in_preferences").into();
            cx.notify();
            return;
        }
        let mut rows = self.rows.clone();
        match self.draft(cx) {
            Ok(d) => rows[self.index] = d,
            Err(e) => {
                self.message = e;
                cx.notify();
                return;
            }
        }
        let input = self.plugin_input(&rows, cx);
        let generation = self.generation;
        self.nav.checking_js = true;
        // A refresh belongs only to the dialog that requested it.
        let target = self.nav.report.upgrade().map(|_| self.nav.report.clone());
        self.message = tr("checking_subtitles").into();
        cx.notify();
        let task = cx.background_executor().spawn(async move {
            let start = std::time::Instant::now();
            let (mut enabled, _) = scripts();
            let profile = &plugin_rules::NETFLIX;
            if selected.contains(profile.id) {
                enabled.insert(profile.id.into(), profile.source.into());
            }
            enabled.retain(|name, _| selected.contains(name));
            let mut data: Value = serde_json::from_str(&input).unwrap();
            let compact = plugin_rules::compact(&data);
            let meta = enabled
                .iter()
                .map(|(key, src)| (key.clone(), plugin_rules::metadata(&compact, src, measure)))
                .collect::<plugin_rules::Metadata>();
            let active =
                plugin_rules::effective(&meta, &enabled.keys().cloned().collect(), lang, &choices);
            let conflict = plugin_rules::conflict(&meta, &active);
            enabled.retain(|key, _| active.contains(key));
            plugin_rules::apply(&mut data, &active);
            let mut report = if conflict.is_some() {
                Vec::new()
            } else {
                scan(&enabled, &data.to_string())
            };
            for (file, info) in meta {
                if info["error"] == true {
                    report.push(Entry {
                        color: 0xff7555,
                        label: format!("{} · {}", file, info["description"].as_str().unwrap_or("")),
                        plugin: file,
                        line: None,
                        request: Value::Null,
                    });
                }
            }
            let report = (report, conflict);
            (enabled, input, report, start.elapsed().as_millis())
        });
        cx.spawn_in(w, async move |weak, cx| {
            let (scripts, input, (report, conflict), elapsed) = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.nav.checking_js = false;
                    cx.notify();
                    if generation != this.generation {
                        return;
                    }
                    if let Some(target) = &target
                        && (target.upgrade().is_none() || !target.ptr_eq(&this.nav.report))
                    {
                        this.message.clear();
                        return;
                    }
                    if !this.same_input(&input, cx) {
                        this.message = tr("data_changed_run_the_checks_again").into();
                        return;
                    }
                    if let Some((a, b)) = conflict {
                        let msg = format!(
                            "{a} ↔ {b}\n{}",
                            tr("choose_one_plugin_in_preferences_js_plugins")
                        );
                        this.message = msg.replace('\n', " · ");
                        w.open_dialog(cx, move |d, _, cx| {
                            d.centered()
                                .title(tr("plugin_conflict"))
                                .child(msg.clone())
                                .footer(commands::footer("OK", None, cx))
                        });
                        return;
                    }
                    if scripts.is_empty() && report.is_empty() {
                        this.message =
                            format!("{} · {}", tr("no_active_plugins_for_language"), lang);
                        return;
                    }
                    this.message.clear();
                    this.plugin_results(scripts, input, report, elapsed, w, cx);
                })
            });
        })
        .detach();
    }
    fn text_choices(&self, i: usize, snapshot: &[Cue], cx: &App) -> Vec<report_choices::Choice> {
        if self.nav.checking_js
            || self.nav.mode.timing()
            || i >= snapshot.len()
            || !wave_track::Track(self.nav.search.delivery).shows(&snapshot[i])
            || self.rows.len() != snapshot.len()
        {
            return vec![];
        }
        let Ok(draft) = self.draft(cx) else {
            return vec![];
        };
        if self
            .rows
            .iter()
            .enumerate()
            .any(|(j, r)| (if j == self.index { &draft } else { r }) != &snapshot[j])
        {
            return vec![];
        }
        let rules = &self.prefs.rules;
        let guide = rules.guide(self.prefs.dictionary.code);
        let limits = rules.limits(self.prefs.dictionary.code);
        let limit = if limits.line > 0 {
            limits.line
        } else if !rules.netflix {
            self.prefs
                .js
                .params
                .get("Line")
                .and_then(|v| v.get("ParamMaxPerLine"))
                .or_else(|| {
                    self.prefs
                        .external_params
                        .get("Line")?
                        .get("ParamMaxPerLine")
                })
                .and_then(Value::as_u64)
                .unwrap_or(37)
        } else {
            return vec![];
        };
        let Cue(a, b, ref raw, _) = snapshot[i];
        let width = |s: &str| {
            guide.map_or_else(|| s.encode_utf16().count() as f64, |g| g.measure(s, 1000).1)
        };
        let long = raw.lines().count() > 2 || raw.lines().any(|line| width(line) > limit as f64);
        if !long && (limits.max == 0 || b - a <= limits.max) {
            return vec![];
        }
        let nf = rules.timing(self.streams.fps.map(|r| r.ratio()));
        let min = nf.map_or(rules.min_ms.max(1000), |n| {
            n.minimum_ms(guide.is_some_and(|g| g.code == "ja"))
        });
        let gap = nf.map_or(rules.min_gap, |n| n.gap_ms());
        let (cuts, visible) = self.scenes.plugin_data();
        report_choices::choices(raw, limit, width, |left, right| {
            if self.nav.mode.locked() || b - a < min * 2 + gap {
                return None;
            }
            let fraction = width(left) / (width(left) + width(right)).max(1.);
            let target = a + ((b - a - gap) as f64 * fraction).round() as u64;
            let align = |t: u64| {
                if self.ass.is_some() {
                    (t + 5) / 10 * 10
                } else {
                    self.streams.fps.map_or(t, |f| f.align(t, t + 1).0)
                }
            };
            let end = align(target);
            let start = align(end + gap);
            if end < a + min
                || start + min > b
                || snapshot.get(i + 1).is_some_and(|r| r.0 < start)
                || nf.map_or(start - end < gap, |n| {
                    n.gap_warning(start as i64 - end as i64)
                        || visible
                            && (n.near_cut(cuts, end, true) || n.near_cut(cuts, start, false))
                })
            {
                return None;
            }
            for (s, d) in [(left, end - a), (right, b - start)] {
                if limits.max > 0 && d > limits.max
                    || limits.cps > 0 && width(s) * 1000. > limits.cps as f64 * d as f64
                {
                    return None;
                }
            }
            Some((end, start))
        })
    }

    fn accept_text_choice(
        &mut self,
        i: usize,
        choice: &report_choices::Choice,
        snapshot: &[Cue],
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.text_choices(i, snapshot, cx).contains(choice) {
            self.message = tr("data_changed_run_the_checks_again").into();
            cx.notify();
            return;
        }
        self.run(Select(i), w, cx);
        if self.index != i {
            return;
        }
        self.checkpoint();
        if let Some((end, start)) = choice.times {
            let mut right = self.rows[i].clone();
            right.0 = start;
            right.2 = choice.right.clone();
            if let Some(e) = &mut right.3 {
                e.scene = false;
            }
            self.rows[i].1 = end;
            self.rows[i].2 = choice.left.clone();
            self.rows.insert(i + 1, right);
            self.timeline.selection = None;
        } else {
            self.rows[i].2 = format!("{}\n{}", choice.left, choice.right);
        }
        self.video.invalidate();
        self.refresh_filter();
        self.load(w, cx);
        self.refresh_report(w, cx);
        cx.notify();
    }

    fn timing_options(&self, i: usize, snapshot: &[Cue], cx: &App) -> Vec<(u64, u64)> {
        if self.nav.mode.locked()
            || self.nav.checking_js
            || self.rows.len() != snapshot.len()
            || i >= snapshot.len()
        {
            return vec![];
        }
        let timing = self.prefs.rules.timing(self.streams.fps.map(|r| r.ratio()));
        let Ok(draft) = self.draft(cx) else {
            return vec![];
        };
        if self
            .rows
            .iter()
            .enumerate()
            .any(|(j, r)| (if j == self.index { &draft } else { r }) != &snapshot[j])
        {
            return vec![];
        }
        let (cuts, visible) = self.scenes.plugin_data();
        let cuts = if visible { cuts } else { &[] };
        let Cue(a, b, ref raw, _) = snapshot[i];
        let guide = self.prefs.rules.guide(self.prefs.dictionary.code);
        let limit = self.prefs.rules.limits(self.prefs.dictionary.code).cps;
        let cps_ms = if limit == 0 {
            0
        } else {
            let count = guide.map_or_else(
                || metrics::count(raw, self.prefs.ignore) as f64,
                |g| g.measure(&metrics::clean(raw, 0), 1000).0,
            );
            (count * 1000. / limit as f64).ceil() as u64
        };
        let shown = |r: &Cue| {
            self.nav
                .search
                .delivery
                .is_none_or(|f| r.delivery().includes(f))
        };
        if !shown(&snapshot[i]) {
            return vec![];
        }
        let prev = snapshot[..i].iter().filter(|r| shown(r)).map(|r| r.1).max();
        let next = metrics::next_start(snapshot, i, self.nav.search.delivery);
        let Some(nf) = timing else {
            let param = |key: &str, fallback| {
                self.prefs
                    .js
                    .params
                    .get("Duration")
                    .and_then(|v| v.get(key))
                    .or_else(|| self.prefs.external_params.get("Duration")?.get(key))
                    .and_then(Value::as_u64)
                    .unwrap_or(fallback)
            };
            let min = self
                .prefs
                .rules
                .min_ms
                .max(param("ParamStrictMinDuration", 1000))
                .max(cps_ms)
                .max(1);
            let max = match self.prefs.rules.max_ms {
                0 => param("ParamStrictMaxDuration", 5000),
                n => n,
            };
            if max < min || max > 35_999_999_999 {
                return vec![];
            }
            let len = (b - a).clamp(min, max);
            let gap = self.prefs.rules.min_gap;
            let lo = prev
                .map_or(0, |t| t + gap)
                .max(i.checked_sub(1).map_or(0, |j| snapshot[j].0));
            let hi = next.map_or(35_999_999_999, |t| t.saturating_sub(gap));
            if hi < lo + len {
                return vec![];
            }
            let mut out = vec![];
            for start in [a, b.saturating_sub(len)] {
                let start = start.clamp(lo, hi - len);
                if (start, start + len) != (a, b)
                    && start.abs_diff(a) <= 1000
                    && (start + len).abs_diff(b) <= 1000
                    && snapshot.get(i + 1).is_none_or(|r| r.0 >= start)
                    && !out.contains(&(start, start + len))
                {
                    out.push((start, start + len));
                }
            }
            return out;
        };
        let jp = guide.is_some_and(|g| g.code == "ja");
        if !nf.near_cut(cuts, a, false)
            && !nf.near_cut(cuts, b, true)
            && !nf.too_short(b - a, jp)
            && b - a <= crate::nf::guides::MAX_MS
            && b - a >= cps_ms
            && !next.is_some_and(|n| nf.gap_warning(n as i64 - b as i64))
        {
            return vec![];
        }
        nf.proposals((a, b), prev, next, cuts, jp, cps_ms)
            .into_iter()
            .filter(|&(start, _)| {
                (i == 0 || snapshot[i - 1].0 <= start)
                    && snapshot.get(i + 1).is_none_or(|r| r.0 >= start)
            })
            .take(4)
            .collect()
    }

    fn accept_timing(
        &mut self,
        i: usize,
        times: (u64, u64),
        snapshot: &[Cue],
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.nav.nf_preview = Default::default();
        if !self.timing_options(i, snapshot, cx).contains(&times) {
            self.message = tr("data_changed_run_the_checks_again").into();
            cx.notify();
            return;
        }
        self.run(Select(i), w, cx);
        if self.index != i {
            return;
        }
        self.rows[i] = snapshot[i].clone();
        self.checkpoint();
        self.rows[i].0 = times.0;
        self.rows[i].1 = times.1;
        self.timeline.selection = None;
        self.timeline.cursor = None;
        self.timeline.offset = None;
        self.video.invalidate();
        self.load(w, cx);
        self.refresh_report(w, cx);
        cx.notify();
    }

    fn plugin_results(
        &mut self,
        scripts: Scripts,
        input: String,
        mut entries: Vec<Entry>,
        elapsed: u128,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gpui_kit::component::menu::{ContextMenuExt, PopupMenuItem};
        use std::{cell::RefCell, rc::Rc};
        let view = cx.entity();
        let order = self.prefs.js.sort;
        let labels: BTreeMap<_, _> = labels(&scripts).into_iter().collect();
        entries.sort_by(|a, b| {
            let (Some(i), Some(j)) = (a.line, b.line) else {
                return a.line.is_some().cmp(&b.line.is_some());
            };
            let group = match order {
                1 => std::cmp::Ordering::Equal,
                2 => labels.get(&a.plugin).cmp(&labels.get(&b.plugin)),
                3 => a.label.cmp(&b.label),
                _ => a.color.cmp(&b.color),
            };
            group
                .then_with(|| {
                    self.rows
                        .get(i)
                        .map(|r| r.0)
                        .cmp(&self.rows.get(j).map(|r| r.0))
                })
                .then(i.cmp(&j))
        });
        let data = Rc::new(Report {
            entries,
            input,
            scripts,
        });
        let mut rows = self.rows.clone();
        if let Ok(d) = self.draft(cx) {
            rows[self.index] = d
        }
        let snapshot = ReportView {
            data,
            rows: Rc::new(rows),
            elapsed,
            state: Rc::new(RefCell::new(Selection::default())),
        };
        if let Some(report) = self.nav.report.upgrade() {
            report.borrow_mut().replace(snapshot);
            w.refresh();
            return;
        }
        let report = Rc::new(RefCell::new(snapshot));
        self.nav.report = Rc::downgrade(&report);
        let dimensions =
            commands::DialogSize::new("report-size.txt", [480., 420.], [340., 135.], 190., cx);
        let handles = [
            UniformListScrollHandle::default(),
            UniformListScrollHandle::default(),
        ];
        w.open_dialog(cx, move |d, w, cx| {
            let snapshot = report.borrow();
            let ReportView {
                data,
                rows,
                elapsed,
                state,
            } = &*snapshot;
            let s = state.borrow();
            let handle = &handles[s.actions as usize];
            let [width, height] = dimensions.dimensions(w);
            let height = px(height);
            let visible: Vec<_> = data
                .entries
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    (!s.hidden.contains(&i) && e.request.get("action").is_some() == s.actions)
                        .then_some(i)
                })
                .collect();
            let count = visible
                .iter()
                .filter(|&&id| data.entries[id].line.is_some())
                .count();
            let len = visible.len();
            let list = {
                let data = data.clone();
                let rows = rows.clone();
                let view = view.clone();
                let state = state.clone();
                uniform_list(
                    ("report-scroll", s.actions as usize),
                    len,
                    move |range: std::ops::Range<usize>, _, cx| {
                        let s = state.borrow();
                        range
                            .map(|pos| {
                                let id = visible[pos];
                                let e = &data.entries[id];
                                let mut row = div()
                                    .id(("issue", id))
                                    .h(px(68.))
                                    .text_size(px(13.))
                                    .line_height(px(19.))
                                    .overflow_hidden()
                                    .flex_none()
                                    .px_2()
                                    .py_1()
                                    .border_b_1()
                                    .border_color(cx.theme().border)
                                    .when(s.ids.contains(&id), |r| {
                                        r.bg(rgb(0x075eb6)).text_color(rgb(0xffffff))
                                    })
                                    .child(
                                        bar()
                                            .child(
                                                div()
                                                    .size(px(10.))
                                                    .rounded_full()
                                                    .bg(rgb(e.color))
                                                    .border_1()
                                                    .border_color(rgb(0x252525)),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(e.label.clone()),
                                            ),
                                    );
                                if let Some(i) = e.line.filter(|&i| i < rows.len()) {
                                    let cue = &rows[i];
                                    let tip = format!("{}\n{}", e.label, cue.2);
                                    let snapshot = rows.clone();
                                    let st = state.clone();
                                    let v = view.clone();
                                    let data = data.clone();
                                    let menu_state = state.clone();
                                    let menu_view = view.clone();
                                    row = row
                                        .child(format!(
                                            "{} → {}     #{}",
                                            stamp(cue.0),
                                            stamp(cue.1),
                                            i + 1
                                        ))
                                        .tooltip(move |w, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                                                .build(w, cx)
                                        })
                                        .child(div().truncate().child(cue.2.replace('\n', "  /  ")))
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, move |ev, w, cx| {
                                            if ev.click_count == 1 {
                                                st.borrow_mut().click(
                                                    id,
                                                    ev.modifiers.control,
                                                    ev.modifiers.shift,
                                                );
                                            }
                                            v.update(cx, |editor, cx| {
                                                if i < editor.rows.len() {
                                                    editor.run(Select(i), w, cx);
                                                }
                                            });
                                            w.refresh()
                                        });
                                    row.context_menu(move |mut m, w, cx| {
                                        if !menu_state.borrow().ids.contains(&id) {
                                            menu_state.borrow_mut().click(id, false, false);
                                            w.refresh()
                                        }
                                        let plugin = data.entries[id].plugin.as_str();
                                        if matches!(plugin,"line.js"|"too_long_line.js"|"too_many_lines.js"|"duration.js"|"profile/netflix.js") {
                                            let options = menu_view.read(cx).text_choices(i,&snapshot,cx);
                                            for choice in options {
                                                let rows=snapshot.clone();
                                                let accept=menu_view.clone();
                                                let kind=if choice.times.is_some() {"1 → 2"} else {tr("word_wrap")};
                                                let left=choice.left.lines().last().unwrap_or("");
                                                let right=choice.right.lines().next().unwrap_or("");
                                                let label=format!("{kind} · {} ↵ {}",left.chars().skip(left.chars().count().saturating_sub(20)).collect::<String>(),right.chars().take(20).collect::<String>());
                                                m=m.item(PopupMenuItem::new(label).on_click(move |_,w,cx| {
                                                    accept.update(cx,|v,cx|v.accept_text_choice(i,&choice,&rows,w,cx));
                                                }));
                                            }
                                        }
                                        if plugin == "profile/netflix.js" || (plugin=="duration.js" && !menu_view.read(cx).prefs.rules.netflix) {
                                            let options = menu_view.read(cx).timing_options(i,&snapshot,cx);
                                            for (n,(a,b)) in options.into_iter().enumerate() {
                                                let edge = |old: u64, new: u64| {
                                                    let delta = new as i64 - old as i64;
                                                    if delta == 0 { stamp(new) } else { format!("{} ({delta:+} ms)", stamp(new)) }
                                                };
                                                let label=format!("{} → {}",edge(snapshot[i].0,a),edge(snapshot[i].1,b));
                                                let name=label.clone();
                                                let view=menu_view.clone();
                                                let accept=view.clone();
                                                let rows=snapshot.clone();
                                                let preview=Rc::new(std::cell::Cell::new(None));
                                                m=m.item(PopupMenuItem::element(move |_,_| {
                                                    let view=view.clone();
                                                    let preview=preview.clone();
                                                    div().id(("nf-pick",n)).w_full().child(label.clone())
                                                        .on_hover(move |hover,w,cx| {
                                                            preview.set(hover.then_some((i,a,b)));
                                                            if *hover {
                                                                view.update(cx,|v,cx| {
                                                                    v.nav.nf_preview=Rc::downgrade(&preview);
                                                                    cx.notify();
                                                                });
                                                            }
                                                            w.refresh();
                                                        })
                                                }).accessibility_label(name).on_click(move |_,w,cx| {
                                                    accept.update(cx,|v,cx|v.accept_timing(i,(a,b),&rows,w,cx));
                                                }));
                                            }
                                            if plugin=="profile/netflix.js" { m=m.item(PopupMenuItem::new(format!("{} ↗",tr("nf.timing")))
                                                .on_click(|_,_,cx|cx.open_url("https://partnerhelp.netflixstudios.com/hc/en-us/articles/360051554394"))).separator(); }
                                        }
                                        for (op, label) in [
                                            "fix_selected_errors",
                                            "fix_all_errors_of_the_same_type_color",
                                            "fix_all_errors_with_the_same_message",
                                            "select_all_errors_of_the_same_type_color",
                                            "select_all_errors_with_the_same_message",
                                            "clear",
                                            "clear_all",
                                        ]
                                        .into_iter()
                                        .enumerate()
                                        {
                                            if matches!(op, 3 | 5) {
                                                m = m.separator()
                                            }
                                            let st = menu_state.clone();
                                            let data = data.clone();
                                            let view = menu_view.clone();
                                            let targets =
                                                st.borrow().targets(&data.entries, id, op);
                                            let disabled = op < 3
                                                && !targets
                                                    .iter()
                                                    .any(|&i| !data.entries[i].request.is_null());
                                            m = m.item(
                                                PopupMenuItem::new(tr(label))
                                                    .disabled(disabled)
                                                    .on_click(move |_, w, cx| {
                                                        if op < 3 {
                                                            let jobs = data.fixes(&targets);
                                                            view.update(cx, |editor, cx| {
                                                                editor.run_js(
                                                                    data.input.clone(),
                                                                    data.scripts
                                                                        .keys()
                                                                        .cloned()
                                                                        .collect(),
                                                                    jobs,
                                                                    w,
                                                                    cx,
                                                                )
                                                            });
                                                        } else {
                                                            let mut st = st.borrow_mut();
                                                            if op < 5 {
                                                                st.ids = targets.clone()
                                                            } else {
                                                                st.hidden.extend(&targets);
                                                                st.ids.clear();
                                                                st.anchor = None;
                                                            }
                                                            w.refresh();
                                                        }
                                                    }),
                                            );
                                        }
                                        m
                                    })
                                    .into_any_element()
                                } else if !e.request.is_null() {
                                    let v = view.clone();
                                    let data = data.clone();
                                    row.child(
                                        ui_button(("js-action", id), cx)
                                            .label(tr("start_2"))
                                            .on_click(move |_, w, cx| {
                                                w.close_dialog(cx);
                                                let e = &data.entries[id];
                                                v.update(cx, |editor, cx| {
                                                    editor.run_js(
                                                        data.input.clone(),
                                                        data.scripts.keys().cloned().collect(),
                                                        vec![(
                                                            data.scripts[&e.plugin].clone(),
                                                            e.request.clone(),
                                                        )],
                                                        w,
                                                        cx,
                                                    )
                                                });
                                            }),
                                    )
                                    .into_any_element()
                                } else {
                                    row.into_any_element()
                                }
                            })
                            .collect::<Vec<_>>()
                    },
                )
                .track_scroll(handle)
                .h(height)
                .w_full()
            };
            let mut tabs = bar();
            for (id, label) in [tr("error_report"), tr("js_actions")]
                .into_iter()
                .enumerate()
            {
                let st = state.clone();
                tabs = tabs.child(
                    ui_button(("report-tab", id), cx)
                        .label(label)
                        .indicate(s.actions == (id == 1), cx)
                        .on_click(move |_, w, _| {
                            let mut s = st.borrow_mut();
                            s.actions = id == 1;
                            w.refresh()
                        }),
                );
            }
            let list = if len == 0 {
                div()
                    .h(height)
                    .child(if s.actions {
                        tr("no_actions")
                    } else {
                        tr("no_errors")
                    })
                    .into_any_element()
            } else {
                controls::scroll_column(list, handle)
                    .h(height)
                    .mr(px(-16.))
                    .into_any_element()
            };
            let status = if s.actions {
                len.to_string()
            } else {
                format!("{}    {elapsed} ms", i18n::counted("count.errors", count))
            };
            d.centered()
                .w(px(width))
                .surface_overlay(dimensions.handles(), dimensions.offset())
                .title(commands::centered(tr("error_report")))
                .child(tabs)
                .child(list)
                .child(status)
        });
    }
    pub fn js_key(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.nav.checking_js || self.rows.is_empty() || self.nav.mode.locked() {
            return;
        }
        let mut rows = self.rows.clone();
        let Ok(draft) = self.draft(cx) else { return };
        rows[self.index] = draft;
        let input = self.plugin_input(&rows, cx);
        let lang = plugin_rules::language(self.prefs.dictionary.code).to_owned();
        let choices = self.prefs.js.languages.clone();
        let enabled = self.selected_plugins();
        let id = id.to_owned();
        let generation = self.generation;
        self.nav.checking_js = true;
        let task = cx.background_executor().spawn(async move {
            let (mut sources, _) = scripts();
            sources.retain(|file, _| enabled.contains(file));
            let compact = plugin_rules::compact(&serde_json::from_str(&input).unwrap());
            let meta = sources
                .iter()
                .map(|(key, src)| (key.clone(), plugin_rules::metadata(&compact, src, measure)))
                .collect();
            let active = plugin_rules::effective(&meta, &enabled, &lang, &choices);
            sources.retain(|file, src| {
                active.contains(file) && file.starts_with("general/action_") && src.contains(&id)
            });
            let job = scan(&sources, &input)
                .into_iter()
                .find(|e| e.request["action"] == id)
                .map(|e| (sources.remove(&e.plugin).unwrap(), e.request));
            (input, active, job)
        });
        cx.spawn_in(w, async move |weak, cx| {
            let (input, active, job) = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.nav.checking_js = false;
                    if generation != this.generation || !this.same_input(&input, cx) {
                        return;
                    }
                    if let Some(job) = job {
                        this.run_js(input, active, vec![job], w, cx)
                    } else {
                        this.message =
                            tr("action_unavailable_check_enabled_js_plugins_and_language").into();
                        cx.notify()
                    }
                })
            });
        })
        .detach();
    }
    fn run_js(
        &mut self,
        input: String,
        active: BTreeSet<String>,
        jobs: Jobs,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.nav.checking_js {
            return;
        }
        // Report navigation changes the active cue, cursor and selection only.
        // Refresh those fields for actions while retaining stale-document protection.
        let mut rows = self.rows.clone();
        let Ok(draft) = self.draft(cx) else { return };
        let Some(row) = rows.get_mut(self.index) else {
            return;
        };
        *row = draft;
        let current = self.plugin_input(&rows, cx);
        if current != input {
            let mut before: Value = serde_json::from_str(&input).unwrap();
            let now: Value = serde_json::from_str(&current).unwrap();
            for field in ["active", "selected", "range", "cursor", "textRange"] {
                before[field] = now[field].clone();
            }
            if before != now {
                self.message = tr("data_changed_run_the_checks_again").into();
                cx.notify();
                return;
            }
        }
        let input = current;
        self.nav.checking_js = true;
        self.message = tr("running_plugin").into();
        cx.notify();
        let generation = self.generation;
        let recheck = jobs.iter().any(|(_, req)| req.get("fixes").is_some());
        let task = cx.background_executor().spawn(async move {
            let mut data: Value = serde_json::from_str(&input).unwrap();
            plugin_rules::apply(&mut data, &active);
            let result = run_jobs(&data.to_string(), jobs);
            (input, result)
        });
        cx.spawn_in(w, async move |weak, cx| {
            let (input, result) = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.nav.checking_js = false;
                    if this.generation == generation {
                        match result.and_then(|out| this.apply_js(&input, out, w, cx)) {
                            Ok(msg) if recheck => {
                                this.message = msg;
                                this.refresh_report(w, cx);
                            }
                            Ok(msg) | Err(msg) => this.message = msg,
                        }
                    }
                    cx.notify()
                })
            });
        })
        .detach();
    }

    fn apply_js(
        &mut self,
        input: &str,
        result: Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        let mut rows = self.rows.clone();
        if rows.is_empty() {
            return Err(tr("data_changed_run_the_checks_again").into());
        }
        let draft = self.draft(cx)?;
        rows[self.index] = draft.clone();
        if self.plugin_input(&rows, cx) != input {
            return Err(tr("data_changed_run_the_checks_again").into());
        }

        let changes: Vec<(usize, u64, u64, String)> =
            serde_json::from_value(result["changes"].clone()).map_err(|e| e.to_string())?;
        let invalid = tr("invalid_plugin_change");
        for (i, a, b, text) in changes {
            let row = rows.get_mut(i).ok_or(invalid)?;
            if b <= a
                || b > 9_007_199_254_740_991
                || text.contains(['\0', '\r'])
                || (self.ass.is_none()
                    && !text.trim().is_empty()
                    && text.trim_end().lines().any(|l| l.trim().is_empty()))
            {
                return Err(invalid.into());
            }
            if (a, b) != (row.0, row.1) {
                if self.nav.mode.locked() {
                    return Err(tr("timing_is_locked").into());
                }
                let (mut start, stop) = self.streams.fps.map_or((a, b), |f| f.align(a, b));
                if self.prefs.rules.netflix && a == row.0 {
                    start = a;
                }
                if start >= stop {
                    return Err(invalid.into());
                }
                row.0 = start;
                row.1 = stop;
            }
            row.2 = text;
        }
        let actors: Vec<(usize, String)> =
            serde_json::from_value(result["actors"].clone()).map_err(|e| e.to_string())?;
        for (i, name) in actors {
            if self.nav.mode.timing()
                || name.contains(['\n', '\r', '\0'])
                || (self.ass.is_some() && name.contains(','))
            {
                return Err(invalid.into());
            }
            let e = rows.get_mut(i).ok_or(invalid)?.ensure_actor();
            e.voice = None;
            e.actor = name;
        }
        let deleted: BTreeSet<usize> =
            serde_json::from_value(result["deleted"].clone()).map_err(|e| e.to_string())?;
        if !deleted.is_empty() {
            if self.nav.mode.locked() {
                return Err(tr("timing_is_locked").into());
            }
            for &i in deleted.iter().rev() {
                if i >= rows.len() {
                    return Err(invalid.into());
                }
                rows.remove(i);
            }
        }
        if rows.windows(2).any(|p| p[0].0 > p[1].0) {
            return Err(invalid.into());
        }
        self.rows[self.index] = draft;
        if rows != self.rows {
            self.stop();
            self.checkpoint();
            self.rows = rows;
            if !deleted.is_empty() {
                self.focus_after_delete(
                    self.index
                        .saturating_sub(deleted.range(..self.index).count()),
                );
                self.selection = Default::default();
                self.timeline.selection = None;
            }
            self.video.invalidate();
            self.load(w, cx);
        }
        let logs = result["logs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n");
        if !logs.is_empty() {
            w.open_dialog(cx, move |d, _, _| {
                d.centered().title("JS").child(
                    div()
                        .id("js-log")
                        .max_h(px(420.))
                        .overflow_y_scroll()
                        .child(logs.clone()),
                )
            });
        }
        Ok(String::new())
    }
}

#[derive(Default)]
pub(super) struct ReportView {
    data: std::rc::Rc<Report>,
    rows: std::rc::Rc<Vec<Cue>>,
    elapsed: u128,
    state: std::rc::Rc<std::cell::RefCell<Selection>>,
}

impl ReportView {
    fn replace(&mut self, next: Self) {
        // Selection and hidden entry indices belong to the previous scan.
        next.state.borrow_mut().actions = self.state.borrow().actions;
        *self = next;
    }
}

#[derive(Default)]
struct Report {
    entries: Vec<Entry>,
    scripts: Scripts,
    input: String,
}
type Jobs = Vec<(String, Value)>;
impl Report {
    fn fixes(&self, ids: &BTreeSet<usize>) -> Jobs {
        let mut groups = BTreeMap::<&str, Vec<usize>>::new();
        for &id in ids {
            let e = &self.entries[id];
            if let Some(i) = e.line
                && !e.request.is_null()
            {
                groups.entry(&e.plugin).or_default().push(i)
            }
        }
        groups
            .into_iter()
            .map(|(key, lines)| (self.scripts[key].clone(), json!({"fixes":lines})))
            .collect()
    }
}
#[derive(Default)]
struct Selection {
    ids: BTreeSet<usize>,
    hidden: BTreeSet<usize>,
    anchor: Option<usize>,
    actions: bool,
}
impl Selection {
    fn click(&mut self, id: usize, ctrl: bool, shift: bool) {
        if !ctrl {
            self.ids.clear()
        }
        if shift && let Some(a) = self.anchor {
            self.ids
                .extend((a.min(id)..=a.max(id)).filter(|n| !self.hidden.contains(n)));
        } else {
            if !self.ids.insert(id) {
                self.ids.remove(&id);
            }
            self.anchor = Some(id);
        }
    }
    fn targets(&self, entries: &[Entry], id: usize, op: usize) -> BTreeSet<usize> {
        entries
            .iter()
            .enumerate()
            .filter(|(i, e)| {
                e.line.is_some()
                    && !self.hidden.contains(i)
                    && match op {
                        1 | 3 => e.plugin == entries[id].plugin,
                        2 | 4 => e.plugin == entries[id].plugin && e.label == entries[id].label,
                        6 => true,
                        _ => self.ids.contains(i),
                    }
            })
            .map(|(i, _)| i)
            .collect()
    }
}
// Pass earlier fixes to subsequent plugins without renumbering subtitle indices.
fn run_jobs(input: &str, jobs: Jobs) -> Result<Value, String> {
    let mut data: Value = serde_json::from_str(input).map_err(|e| e.to_string())?;
    let mut result = json!({"changes":[],"actors":[],"deleted":[],"logs":[]});
    for (source, request) in jobs {
        let mut out = js_engine::run(&data.to_string(), &source, &request, measure)?;
        for key in ["changes", "actors", "deleted", "logs"] {
            let items = out[key].as_array_mut().ok_or("JS result")?;
            if key == "changes" || key == "actors" {
                for item in items.iter() {
                    let i = item[0].as_u64().ok_or("JS index")? as usize;
                    let row = data["rows"].get_mut(i).ok_or("JS index")?;
                    if key == "actors" {
                        row[3] = item[1].clone()
                    } else {
                        for n in 0..3 {
                            row[n] = item[n + 1].clone()
                        }
                    }
                }
            }
            result[key].as_array_mut().unwrap().append(items);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod report_tests {
    use super::{Entry, Selection};
    use serde_json::json;
    #[test]
    fn refreshed_report_replaces_old_jobs_and_row_indices() {
        use super::{Report, ReportView};
        let mut view = ReportView::default();
        {
            let mut s = view.state.borrow_mut();
            s.click(2, false, false);
            s.hidden.insert(1);
            s.actions = true;
        }
        let next = ReportView {
            data: Report {
                input: "after".into(),
                ..Default::default()
            }
            .into(),
            elapsed: 42,
            ..Default::default()
        };
        view.replace(next);
        assert_eq!(view.data.input, "after");
        assert_eq!(view.elapsed, 42);
        let s = view.state.borrow();
        assert!(s.actions);
        assert!(s.ids.is_empty() && s.hidden.is_empty() && s.anchor.is_none());
    }

    #[test]
    fn report_selection_and_groups() {
        let entries = [("A", "x"), ("A", "y"), ("B", "x"), ("A", "x")].map(|(p, msg)| Entry {
            plugin: p.into(),
            label: msg.into(),
            color: 42,
            line: Some(0),
            request: json!({"fix":0}),
        });
        let mut s = Selection::default();
        s.click(0, false, false);
        s.click(2, false, true);
        assert_eq!(s.ids, [0, 1, 2].into());
        s.click(1, true, false);
        assert_eq!(s.targets(&entries, 0, 0), [0, 2].into());
        assert_eq!(s.targets(&entries, 0, 1), [0, 1, 3].into());
        assert_eq!(s.targets(&entries, 0, 2), [0, 3].into());
        s.hidden.insert(3);
        assert_eq!(s.targets(&entries, 0, 4), [0].into());
        assert_eq!(s.targets(&entries, 0, 6), [0, 1, 2].into());
    }
}
