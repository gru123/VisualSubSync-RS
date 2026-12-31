use super::*;
use std::collections::BTreeMap;
pub const ACTIONS: [(&str, &str, &str); 182] = [
    ("open", "open_subtitle", ""),
    ("new", "new_project", "Ctrl+N"),
    ("project", "open_project", "Ctrl+O"),
    ("redo", "redo", "Ctrl+Y"),
    ("find", "find", "Ctrl+F"),
    ("again", "find_next", "F3"),
    ("goto", "goto", "Ctrl+G"),
    ("delay", "delay", "Ctrl+D"),
    ("save", "save", "Ctrl+S"),
    ("media", "open_movie_or_audio", ""),
    ("apply", "apply_subtitle", "Ctrl+Enter"),
    ("undo", "undo", "Ctrl+Z"),
    ("add", "insert_subtitle_after_current", "Alt+Insert"),
    ("before", "insert_subtitle_before_current", ""),
    ("remove", "delete_subtitle", "Delete"),
    ("prev", "previous_subtitle", "Ctrl+Up"),
    ("next", "next_subtitle", "Ctrl+Down"),
    ("play", "play", "F1"),
    ("stop", "stop", ""),
    ("earlier", "shift_by_5_frames", "F7"),
    ("later", "shift_by_5_frames_2", "F8"),
    ("cinema", "full_screen", "F11"),
    ("video", "toggle_video", "F4"),
    ("follow", "follow_subtitle", ""),
    ("zoom_in", "zoom_in_2", ""),
    ("zoom_out", "zoom_out_2", ""),
    ("zoom_cue", "zoom_to_current_subtitle", ""),
    ("zoom_reset", "zoom_all", ""),
    ("gain_up", "increase_waveform_amplitude", ""),
    ("gain_down", "decrease_waveform_amplitude", ""),
    ("frames", "change_the_time_format", ""),
    ("pause", "pause", "Escape"),
    ("play_prev", "play_previous_subtitle", "F5"),
    ("play_next", "play_next_subtitle", "F6"),
    ("play_current", "play_subtitle", ""),
    ("split_cursor", "split_at_cursor", "Alt+A"),
    ("wave_add", "add_subtitle", "Ctrl+W"),
    ("wave_set", "set_subtitle_time", "Ctrl+T"),
    ("start-frame", "shift_start_time_by_1_frame", "Ctrl+J"),
    ("start+frame", "shift_start_time_by_1_frame_2", "Ctrl+K"),
    ("start-10", "shift_start_time_by_2_frames", ""),
    ("start+10", "shift_start_time_by_2_frames_2", ""),
    ("start-100", "shift_start_time_by_5_frames", ""),
    ("start+100", "shift_start_time_by_5_frames_2", ""),
    ("stop-frame", "shift_stop_time_by_1_frame", "Ctrl+Shift+J"),
    ("stop+frame", "shift_stop_time_by_1_frame_2", "Ctrl+Shift+K"),
    ("stop-10", "shift_stop_time_by_2_frames", ""),
    ("stop+10", "shift_stop_time_by_2_frames_2", ""),
    ("stop-100", "shift_stop_time_by_5_frames", ""),
    ("stop+100", "shift_stop_time_by_5_frames_2", ""),
    ("rate60", "playback_rate_60", ""),
    ("rate70", "playback_rate_70", ""),
    ("rate80", "playback_rate_80", ""),
    ("rate90", "playback_rate_90", ""),
    ("rate100", "playback_rate_100", ""),
    ("properties", "project_properties", ""),
    ("write", "save_project", ""),
    ("folder", "open_project_folder", ""),
    ("close", "close", ""),
    ("translate", "translate", ""),
    ("ref", "open_reference_vo", ""),
    ("ref2", "open_reference_vo_2", ""),
    ("as", "save_as", ""),
    ("preset", "load_preset", ""),
    ("exit", "exit", ""),
    ("refs", "show_hide_reference_vo", ""),
    ("scene", "show_hide_scene_change", ""),
    ("silent", "show_silent_zones", ""),
    ("wave_vo2", "prefer_vo_2_on_waveform", ""),
    ("speaker_bars", "show_speaker_bars", ""),
    ("logs", "show_hide_logs", ""),
    ("loop", "loop", ""),
    ("end", "play_to_end", ""),
    ("speech", "speech_to_text_2", ""),
    ("voices", "speaker_diarization_2", ""),
    (
        "join_all",
        "remove_line_breaks_in_all_subtitles",
        "",
    ),
    ("js_check", "error_report", ""),
    ("merge_sentences", "merge_sentences", ""),
    ("split_dialogs", "split_all_dialogues", ""),
    ("docx", "dialogue_list_docx", ""),
    ("about", "about", ""),
    ("fn_view", "fn.view", ""),
    ("timing", "normal_timing_edit", ""),
    ("vertical", "zoom_vertical", ""),
    ("cut_add", "insert_scene_change", ""),
    ("cut_remove", "delete_scene_change", ""),
    ("wrap", "wrap_around_scene_change", ""),
    ("marker", "insert_karaoke_marker", ""),
    ("paste_cursor", "paste_at_cursor", ""),
    ("vo_create", "create_from_vo", ""),
    ("dialog", "merge_into_a_dialogue", ""),
    ("fix", "fix_errors", ""),
    ("strip", "strip_tags", ""),
    ("join", "remove_line_breaks", ""),
    ("karaoke", "create_karaoke", ""),
    ("clear_k", "clear_karaoke", ""),
    ("merge", "merge", "Alt+M"),
    ("italic", "text_in_italic", "Ctrl+I"),
    ("bold", "bold", "Ctrl+B"),
    ("underline", "underline", "Ctrl+U"),
    ("style0", "text_color", ""),
    ("style1", "text_size", ""),
    ("style2", "top_left", ""),
    ("style3", "top_center", ""),
    ("style4", "top_right", ""),
    ("style5", "bottom_left", ""),
    ("style6", "bottom_center", ""),
    ("style7", "bottom_right", ""),
    ("style8", "middle_left", ""),
    ("style9", "middle_center", ""),
    ("style10", "middle_right", ""),
    ("style11", "lowercase", ""),
    ("style12", "uppercase", ""),
    ("style13", "capitalize_every_word", ""),
    ("clear_selection", "clear_selection", ""),
    ("focus_all", "focus_editor_and_select_text", ""),
    ("toggle_timing", "Normal ↔ Timing", ""),
    ("spell_toggle", "spell_checking", ""),
    ("merge_next", "merge_with_next", ""),
    ("merge_prev", "merge_with_previous", ""),
    ("selection_cut", "find_scene_change_in_selection", ""),
    ("reload", "reload_subtitles", ""),
    ("isolate", "isolate_vocals_slow", ""),
    ("wave_text", "show_subtitle_text_on_waveform", ""),
    ("tail_cursor", "shift_subtitles_from_current_to_cursor", ""),
    ("prev_silence", "move_backward_to_closest_silent_zone", ""),
    ("next_silence", "move_forward_to_closest_silent_zone", ""),
    (
        "toggle_overlap",
        "toggle_mouse_overlap_prevention",
        "",
    ),
    ("tail_+10", "shift_subtitles_from_current_by_10_ms_2", ""),
    ("tail_-10", "shift_subtitles_from_current_by_10_ms", ""),
    ("tail_+50", "shift_subtitles_from_current_by_50_ms_2", ""),
    ("tail_-50", "shift_subtitles_from_current_by_50_ms", ""),
    ("tail_+100", "shift_subtitles_from_current_by_100_ms_2", ""),
    ("tail_-100", "shift_subtitles_from_current_by_100_ms", ""),
    ("tail_+200", "shift_subtitles_from_current_by_200_ms_2", ""),
    ("tail_-200", "shift_subtitles_from_current_by_200_ms", ""),
    ("preferences", "preferences", ""),
    ("scan_cuts", "scan_for_scene_changes", ""),
    ("focus_editor", "focus_editor", ""),
    ("peak_forward", "shift_waveform_forward", ""),
    ("peak_back", "shift_waveform_backward", ""),
    ("scroll_left", "WAV display · ←", ""),
    ("scroll_right", "WAV display · →", ""),
    ("frame_cursor", "show_frame_at_cursor", ""),
    ("frame_start", "show_start_frame", ""),
    ("frame_stop", "show_stop_frame", ""),
    ("edge_start", "set_subtitle_start_time", ""),
    ("edge_stop", "set_subtitle_stop_time", ""),
    ("edge_next", "set_stop_time_and_go_to_next", ""),
    ("before_one", "play_1_s_before_start", ""),
    (
        "before_end",
        "play_from_1_s_before_start_to_end",
        "",
    ),
    ("selection_start", "play_selection_start", ""),
    ("selection_end", "play_selection_end", ""),
    ("loop_start", "loop_selection_start", ""),
    ("loop_end", "loop_selection_end", ""),
    ("ms_start+10", "shift_start_time_10_ms_2", ""),
    ("ms_start-10", "shift_start_time_10_ms", ""),
    ("ms_start+100", "shift_start_time_100_ms_2", ""),
    ("ms_start-100", "shift_start_time_100_ms", ""),
    ("ms_stop+10", "shift_stop_time_10_ms_2", ""),
    ("ms_stop-10", "shift_stop_time_10_ms", ""),
    ("ms_stop+100", "shift_stop_time_100_ms_2", ""),
    ("ms_stop-100", "shift_stop_time_100_ms", ""),
    ("JSAction_aBitFast", "[js] Extend to A bit fast", ""),
    ("JSAction_Good", "[js] Extend to Good", ""),
    ("JSAction_Perfect", "[js] Extend to Perfect", ""),
    ("JSAction_MaskText", "[js] Mask text", ""),
    (
        "JSAction_MoveNextToAudioCursor",
        "[js] Move current and next subtitles to audio cursor",
        "",
    ),
    (
        "JSAction_NormalizeTimings",
        "[js] Normalize all timings",
        "",
    ),
    ("JSAction_QuickStats", "[js] Quick stats", ""),
    ("JSAction_OneLineText", "[js] Remove line breaks", ""),
    ("JSAction_SplitAtCursor", "[js] Split text at cursor", ""),
    ("JSAction_ToggleCase", "[js] Toggle case", ""),
    ("JSAction_ToggleDialogue", "[js] Toggle dialogue", ""),
    ("JSAction_EarlierSync", "[js] Earlier sync", ""),
    ("JSAction_LaterSync", "[js] Later sync", ""),
    ("JSAction_Resync1", "[js] Resync · 1", ""),
    ("JSAction_Resync2", "[js] Resync · 2", ""),
    ("JSAction_split_line", "[js] Split line", ""),
    ("JSAction_typos", "[js] Fix typos", ""),
    ("JSAction_addsharp", "[js] Add sharp", ""),
    ("JSAction_remove_tag", "[js] Remove tags", ""),
];
const BUILTINS: [&str; 4] = ["Spirit", "Enhanced", "Baguette", "VSS 2 (Greek)"];
pub fn preset(n: usize) -> Bindings {
    use WorkMode::*;
    let mut map = Bindings::new();
    for (id, _, default) in ACTIONS {
        if !default.is_empty() {
            for mode in [Normal, Timing] {
                map.insert(slot(mode, id), String::new());
            }
        }
    }
    for (id, key) in [
        ("stop", "Escape"),
        ("play", "F1"),
        ("video", "F4"),
        ("save", "Ctrl+S"),
        ("undo", "Ctrl+Z"),
        ("redo", "Ctrl+Y"),
    ] {
        for mode in [Normal, Timing] {
            map.insert(slot(mode, id), key.into());
        }
    }
    let mut bind = |id: &str, key: &str| {
        map.insert(id.into(), key.into());
    };
    for (id, key) in [
        ("loop", "F2"),
        ("new", "Ctrl+N"),
        ("project", "Ctrl+O"),
        ("find", "Ctrl+F"),
        ("again", "F3"),
        ("delay", "Ctrl+D"),
        ("play_next", "F6"),
        ("play_prev", "F5"),
        ("goto", "Ctrl+G"),
        ("clear_selection", "F7"),
        ("wave_add", "Ctrl+W"),
        ("wave_set", "Ctrl+T"),
        ("italic", "Ctrl+I"),
        ("JSAction_QuickStats", "Ctrl+M"),
    ] {
        bind(id, key)
    }
    if n == 0 || n == 2 {
        for (id, key) in [
            ("start-frame", "Ctrl+J"),
            ("start+frame", "Ctrl+K"),
            ("stop-frame", "Ctrl+Shift+J"),
            ("stop+frame", "Ctrl+Shift+K"),
            ("JSAction_aBitFast", "Ctrl+Alt+Shift+P"),
            ("JSAction_Good", "Ctrl+Shift+P"),
            ("JSAction_Perfect", "Ctrl+P"),
            ("JSAction_MaskText", "Ctrl+Shift+M"),
            ("JSAction_MoveNextToAudioCursor", "Ctrl+Alt+Shift+T"),
            ("JSAction_NormalizeTimings", "Ctrl+Shift+N"),
            ("JSAction_OneLineText", "Ctrl+Shift+L"),
            ("JSAction_SplitAtCursor", "Ctrl+Shift+C"),
            ("JSAction_ToggleCase", "Ctrl+Shift+U"),
            ("JSAction_ToggleDialogue", "Ctrl+Shift+D"),
        ] {
            bind(id, key)
        }
    }
    if n != 0 {
        for (id, key) in [
            ("peak_forward", "Ctrl+Shift+F"),
            ("peak_back", "Ctrl+Shift+B"),
            ("JSAction_split_line", "Ctrl+E"),
            ("JSAction_typos", "Ctrl+H"),
        ] {
            bind(id, key)
        }
    }
    if matches!(n, 1 | 3) {
        bind("JSAction_addsharp", "Ctrl+À")
    }
    if n == 3 {
        bind("wrap", "Delete")
    }
    map
}
use list_edit::WorkMode;

fn slot(mode: WorkMode, id: &str) -> String {
    match mode {
        WorkMode::Normal => id.to_owned(),
        WorkMode::Timing => format!("timing:{id}"),
        WorkMode::Edit => format!("edit:{id}"),
    }
}
pub(super) fn lookup<'a>(map: &'a BTreeMap<String, String>, mode: WorkMode, id: &str) -> &'a str {
    if let Some(key) = map.get(&slot(mode, id)) {
        return key;
    }
    let default = ACTIONS.iter().find(|r| r.0 == id).map_or("", |r| r.2);
    if !default.is_empty()
        && map.iter().any(|(k, v)| {
            v == default
                && match mode {
                    WorkMode::Normal => !k.contains(':'),
                    WorkMode::Timing => k.starts_with("timing:"),
                    WorkMode::Edit => k.starts_with("edit:"),
                }
        })
    {
        return "";
    }
    default
}
// Keep legacy action IDs so saved shortcuts in every mode still work.
fn edge_shift(id: &str) -> Option<(bool, i8)> {
    let (end, offset) = if let Some(offset) = id.strip_prefix("start") {
        (false, offset)
    } else {
        (true, id.strip_prefix("stop")?)
    };
    let delta = match offset {
        "+frame" => 1,
        "-frame" => -1,
        "+10" => 2,
        "-10" => -2,
        "+100" => 5,
        "-100" => -5,
        _ => return None,
    };
    Some((end, delta))
}

fn frame_step(ms: u64, delta: i8, (n, d): (u64, u64)) -> u64 {
    let (n, d) = (n as u128, d as u128 * 1000);
    let frame = (ms as u128 * n + d / 2) / d;
    let next = frame.saturating_add_signed(delta as i128);
    ((next * d + n / 2) / n) as u64
}
pub fn display_binding(binding: &str) -> String {
    if cfg!(target_os = "macos") {
        match binding {
            "Ctrl+Y" => "⇧⌘Z".into(),
            "Ctrl+Q" | "Ctrl+H" | "Ctrl+W" | "Ctrl+," => binding.replace("Ctrl+", "⌃"),
            _ => binding
                .replace("Ctrl+", "⌘")
                .replace("Alt+", "⌥")
                .replace("Shift+", "⇧"),
        }
    } else {
        binding.to_owned()
    }
}
pub fn chord(key: &Keystroke) -> String {
    let m = key.modifiers;
    let mut s = String::new();
    if m.control || (cfg!(target_os = "macos") && m.platform) {
        s.push_str("Ctrl+")
    }
    if m.alt {
        s.push_str("Alt+")
    }
    if m.shift {
        s.push_str("Shift+")
    }
    let mut chars = key.key.chars();
    if let Some(first) = chars.next() {
        s.extend(first.to_uppercase());
        s.push_str(chars.as_str())
    }
    s
}
impl Editor {
    pub fn hint(&self, id: &str) -> &str {
        lookup(&self.prefs.shortcuts, self.nav.mode, id)
    }
    pub fn swap_frames(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.streams.fps.is_none() {
            self.message = "open_a_video_with_a_known_frame_rate".into();
            cx.notify();
            return;
        }
        if self.change_time_mode(!self.prefs.frames, self.streams.fps, w, cx) {
            self.persist_settings(cx)
        }
    }
    pub fn shortcut(&mut self, key: &Keystroke, w: &mut Window, cx: &mut Context<Self>) -> bool {
        // AppKit and focused text fields own standard Command shortcuts.
        // Other editor commands reuse the stored Ctrl bindings.
        let command = cfg!(target_os = "macos") && key.modifiers.platform;
        if self.dialog
            || (key.modifiers.platform
                && (!command
                    || key.modifiers.control
                    || matches!(
                        key.key.as_str(),
                        "a" | "c"
                            | "v"
                            | "x"
                            | "z"
                            | "w"
                            | "q"
                            | "h"
                            | ","
                            | "left"
                            | "right"
                            | "up"
                            | "down"
                    )))
        {
            return false;
        }
        let code = chord(key);
        if code.is_empty() || (code == "Delete" && !self.list_focus.is_focused(w)) {
            return false;
        }
        if key.key.chars().count() == 1 && !command && !key.modifiers.control && !key.modifiers.alt
        {
            return false;
        }
        let Some((id, _, _)) = ACTIONS.iter().find(|a| self.hint(a.0) == code) else {
            return false;
        };
        if self.menu_flags(id).0 && (command || *id == "isolate") {
            return false;
        }
        if *id == "pause"
            && code == "Escape"
            && self.nav.range.is_none()
            && self.nav.resume.is_none()
        {
            return false;
        }
        self.command(id, w, cx);
        true
    }
    fn shift_tail(
        &mut self,
        step: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.nav.mode.locked() || self.rows.is_empty() {
            return Ok(());
        }
        let draft = self.draft(cx)?;
        let delta = if step == "cursor" {
            self.timeline.cursor.ok_or(tr("place_the_cursor_on_the_waveform"))? as i64 - draft.0 as i64
        } else {
            step.parse::<i64>()
                .map_err(|_| tr("invalid_value"))?
        };
        if delta == 0 {
            return Ok(());
        }
        let track = wave_track::Track(self.nav.search.delivery);
        if !track.shows(&draft) {
            return Ok(());
        }
        let original = &self.rows[self.index..];
        let mut tail: Vec<_> = track.rows(original).map(|(_, cue)| cue.clone()).collect();
        tail[0] = draft.clone();
        project::shift(&mut tail, delta.max(0) as u64, (-delta).max(0) as u64)?;
        if self.ass.is_none()
            && let Some(rate) = self.streams.fps
        {
            for r in &mut tail {
                (r.0, r.1) = rate.align(r.0, r.1);
            }
        }
        if tail[0].0 < draft.0
            && let Some(stop) = track.insertion_bounds(&self.rows, self.index).0
            && stop + self.prefs.rules.gap_ms(self.streams.fps.map(|r| r.ratio())) > tail[0].0
        {
            return Err(tr("insufficient_gap_after_previous_subtitle").into());
        }
        if track.0.is_some() && self.index > 0 && tail[0].0 < self.rows[self.index - 1].0 {
            return Err(tr("the_shift_would_change_subtitle_order").into());
        }
        let tail = track.shifted_tail(original, tail)
            .ok_or(tr("the_shift_would_change_subtitle_order"))?;
        if original == tail {
            self.message = tr("shift_too_small_for_frame_alignment").into();
            cx.notify();
            return Ok(());
        }
        self.stop();
        self.rows[self.index] = draft;
        self.checkpoint();
        self.rows.truncate(self.index);
        self.rows.extend(tail);
        self.message.clear();
        self.timeline.selection = None;
        self.load(w, cx);
        cx.notify();
        Ok(())
    }
    pub fn dispatch_shortcut(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if id.starts_with("JSAction_") {
            self.js_key(id, w, cx);
            return true;
        }
        if let Some(step) = id.strip_prefix("tail_") {
            if let Err(msg) = self.shift_tail(step, w, cx) {
                self.message = msg;
                cx.notify()
            }
            return true;
        }
        if id == "toggle_overlap" {
            self.prefs.wave.prevent_overlap = !self.prefs.wave.prevent_overlap;
            self.persist_settings(cx);
            return true;
        }
        if matches!(id, "next_silence" | "prev_silence") {
            let at = self.timeline.cursor.unwrap_or(self.current().0);
            if let Some(t) = self.timeline.silence_start(at, id == "next_silence") {
                self.stop();
                self.timeline.cursor = Some(t);
                self.timeline.selection = None;
                self.timeline.seek(t);
                self.video.edge = Some(t);
                self.message.clear();
            } else {
                self.message = tr("no_silent_zone_found").into()
            }
            cx.notify();
            return true;
        }
        if id == "clear_selection" {
            self.timeline.selection = None;
            self.selection = Default::default();
            cx.notify();
            return true;
        }
        if id == "preferences" {
            self.preferences_panel(w, cx);
            return true;
        }
        if id == "scan_cuts" {
            if self.media.is_some() {
                self.recalculate(scenes::Method::Cpu, cx)
            }
            return true;
        }
        match id {
            "focus_all" => {
                self.text.update(cx, |field, cx| {
                    field.focus(w, cx);
                    field.set_selected_range(0..field.value().len(), cx)
                });
                return true;
            }
            "toggle_timing" => {
                self.nav.mode = if self.nav.mode.timing() {
                    WorkMode::Normal
                } else {
                    WorkMode::Timing
                };
                self.timing_hold = None;
                w.focus(&self.list_focus, cx);
                cx.notify();
                return true;
            }
            "spell_toggle" => {
                self.prefs.spell = !self.prefs.spell;
                self.load_spelling(cx);
                self.persist_settings(cx);
                return true;
            }
            "wave_text" => {
                self.prefs.wave.captions = !self.prefs.wave.captions;
                self.persist_settings(cx);
                return true;
            }
            "merge_next" | "merge_prev" => {
                let track = wave_track::Track(self.nav.search.delivery);
                let neighbour = if id == "merge_next" {
                    track.next(&self.rows, self.index)
                } else {
                    track.previous(&self.rows, self.index)
                };
                if self.nav.mode.allows(list_edit::Edit::Merge)
                    && let Some(i) = neighbour
                {
                    self.selection.rows = [self.index, i].into();
                    self.list_edit(list_edit::Edit::Merge, w, cx);
                }
                return true;
            }
            "selection_cut" => {
                if let Some((a, b)) = self.timeline.selection
                    && let Some(&cut) = self.scenes.visible(a, b.saturating_sub(a)).first()
                {
                    self.stop();
                    self.timeline.cursor = Some(cut);
                    self.video.edge = Some(cut);
                    cx.notify();
                }
                return true;
            }
            "reload" => {
                if let Some(file) = self.prefs.source.clone() {
                    self.read_subtitles(file, Open, None, w, cx)
                }
                return true;
            }
            _ => {}
        }
        if id == "focus_editor" {
            self.text.update(cx, |field, cx| field.focus(w, cx));
            return true;
        }
        if matches!(id, "peak_forward" | "peak_back") {
            if let Some(cursor) = self.timeline.cursor {
                let i = (cursor / vss_dark::audio::STEP) as usize;
                if i < self.timeline.samples.len() {
                    let data = std::sync::Arc::make_mut(&mut self.timeline.samples);
                    let n = data.len();
                    if id == "peak_forward" {
                        data.copy_within(i..n - 1, i + 1);
                        data[i] = Default::default()
                    } else {
                        data.copy_within(i + 1.., i);
                        data[n - 1] = Default::default()
                    }
                    self.timeline.summary = vss_dark::audio::overview(data).into();
                    cx.notify()
                }
            }
            return true;
        }
        if matches!(id, "scroll_left" | "scroll_right") {
            let (a, b) = (self.current().0, self.current().1);
            let (left, len) = self.timeline.range(a, b);
            let step = (len / 4).max(1);
            self.timeline.offset = Some(if id == "scroll_left" {
                left.saturating_sub(step)
            } else {
                (left + step).min(self.timeline.duration().saturating_sub(len))
            });
            cx.notify();
            return true;
        }
        if matches!(id, "frame_cursor" | "frame_start" | "frame_stop") {
            let t = match id {
                "frame_stop" => self.current().1.saturating_sub(1),
                "frame_cursor" => self.timeline.cursor.unwrap_or(self.current().0),
                _ => self.current().0,
            };
            self.stop();
            self.video.edge = Some(t);
            cx.notify();
            return true;
        }
        let track = wave_track::Track(self.nav.search.delivery);
        if matches!(id, "edge_start" | "edge_stop" | "edge_next") {
            if let Some(t) = self.timeline.cursor
                && !self.nav.mode.locked()
                && self.rows.get(self.index).is_some_and(|r| track.shows(r))
            {
                self.run(Edge(t, id != "edge_start"), w, cx);
                if id == "edge_next" && self.message.is_empty()
                    && let Some(next) = track.next(&self.rows, self.index)
                {
                    self.run(Select(next), w, cx)
                }
            }
            return true;
        }
        if matches!(
            id,
            "before_one"
                | "before_end"
                | "selection_start"
                | "selection_end"
                | "loop_start"
                | "loop_end"
        ) {
            let (a, b) = self
                .timeline
                .selection
                .unwrap_or((self.current().0, self.current().1));
            let range = match id {
                "before_one" => (self.current().0.saturating_sub(1000), self.current().0),
                "before_end" => (self.current().0.saturating_sub(1000), self.current().1),
                "selection_start" | "loop_start" => (a, b.min(a + 1000)),
                _ => (a.max(b.saturating_sub(1000)), b),
            };
            if range.1 > range.0 {
                self.nav.repeat = id.starts_with("loop_");
                self.nav.resume = Some(range);
                self.run(Play, w, cx);
            }
            return true;
        }
        if let Some(edge) = id.strip_prefix("ms_") {
            let end = edge.starts_with("stop");
            if let Ok(delta) = edge
                .trim_start_matches("stop")
                .trim_start_matches("start")
                .parse::<i64>()
                && !self.nav.mode.locked()
                && !self.rows.is_empty()
            {
                let t = if end {
                    self.current().1
                } else {
                    self.current().0
                };
                self.run(Edge(t.saturating_add_signed(delta), end), w, cx)
            }
            return true;
        }
        if id == "js_check" {
            self.check_plugins(w, cx);
            return true;
        }
        if self.wave_binding(id, w, cx) || self.list_binding(id, w, cx) {
            return true;
        }
        if let Some((end, delta)) = edge_shift(id) {
            if self.nav.mode.locked() || self.rows.is_empty() {
                return true;
            }
            let Some(rate) = self.streams.fps else {
                self.message = tr("open_a_video_with_a_known_frame_rate").into();
                cx.notify();
                return true;
            };
            let ms = if end {
                self.current().1
            } else {
                self.current().0
            };
            let target = frame_step(ms, delta, rate.ratio());
            if ms != target {
                self.run(Edge(target, end), w, cx);
            }
            return true;
        }
        if let Some(ids) = &self.nav.search.filtered
            && matches!(id, "prev" | "next")
        {
            let i = if id == "next" {
                ids.iter().copied().find(|&n| n > self.index)
            } else {
                ids.iter().rev().copied().find(|&n| n < self.index)
            };
            if let Some(i) = i {
                self.run(Select(i), w, cx);
            }
            return true;
        }
        let a = match id {
            "play_prev" | "play_next" | "play_current" => {
                let index = match id {
                    "play_prev" => track.previous(&self.rows, self.index),
                    "play_next" => track.next(&self.rows, self.index),
                    _ => Some(self.index),
                };
                let Some(i) = index.filter(|&i| self.rows.get(i).is_some_and(|c| track.shows(c))) else {
                    return true;
                };
                self.run(Select(i), w, cx);
                if self.index == i && self.message.is_empty() {
                    self.run(Play, w, cx);
                }
                return true;
            }
            "fn_view" => {
                let mode = wave_track::Track(self.nav.search.delivery).next_view();
                self.show_delivery(mode, w, cx);
                return true;
            }
            "timing" => {
                self.nav.mode = self.nav.mode.next();
                self.hover_edge = false;
                w.focus(&self.list_focus, cx);
                cx.notify();
                return true;
            }
            "vertical" => {
                self.vertical_zoom(w, cx);
                return true;
            }
            _ if id.starts_with("rate") => {
                if let Ok(rate) = id[4..].parse() {
                    self.nav.rate = Some(rate);
                    if self.playhead.is_some() {
                        self.pause();
                        self.run(Play, w, cx);
                    }
                    cx.notify();
                }
                return true;
            }
            "open" => Open,
            "save" => Save,
            "media" => Audio,
            "apply" => Apply,
            "undo" => Undo,
            "add" => Add,
            "before" => Insert(self.index, true),
            "remove" if !self.selection.rows.is_empty() => {
                self.list_edit(list_edit::Edit::Delete, w, cx);
                return true;
            }
            "remove" => Remove,
            "prev" => Select(self.index.saturating_sub(1)),
            "next" => Select((self.index + 1).min(self.rows.len().saturating_sub(1))),
            "play" => Play,
            "earlier" => Shift(-5),
            "later" => Shift(5),
            "video" => ToggleVideo,
            "follow" => Follow,
            "zoom_in" | "zoom_out" | "zoom_cue" | "zoom_reset" => {
                let Cue(a, b, _, _) = *self.current();
                if id == "zoom_cue"
                    && let Some((left, right)) = self.timeline.selection
                {
                    self.timeline.zoom = Some((right - left).max(500));
                    self.timeline.seek(left + (right - left) / 2);
                    cx.notify();
                    return true;
                }
                let (start, span) = self.timeline.range(a, b);
                self.timeline.zoom = match id {
                    "zoom_in" => Some((span / 2).max(500)),
                    "zoom_out" => Some((span * 2).min(36000000000)),
                    "zoom_cue" => Some(b.saturating_sub(a) + 500),
                    "zoom_reset" => Some(
                        self.timeline
                            .duration()
                            .max(self.rows.last().map_or(0, |r| r.1))
                            .max(500),
                    ),
                    _ => None,
                };
                if matches!(id, "zoom_in" | "zoom_out") && self.timeline.offset.is_some() {
                    self.timeline.seek(start + span / 2)
                } else {
                    if id == "zoom_cue" {
                        self.timeline.cursor = None;
                    }
                    self.timeline.offset = (id == "zoom_reset").then_some(0)
                }
                cx.notify();
                return true;
            }
            "gain_up" => Gain(25),
            "gain_down" => Gain(-25),
            "stop" => {
                self.stop();
                cx.notify();
                return true;
            }
            "cinema" => {
                self.start_cinema(w, cx);
                return true;
            }
            "frames" => {
                self.swap_frames(w, cx);
                return true;
            }
            _ => return false,
        };
        self.run(a, w, cx);
        true
    }
}
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
type Bindings = BTreeMap<String, String>;
#[derive(Clone)]
pub(super) struct Draft {
    pub saved: Rc<RefCell<BTreeMap<String, Bindings>>>,
    pub map: Rc<RefCell<Bindings>>,
    search: Entity<InputState>,
    scroll: ScrollHandle,
    focus: FocusHandle,
    capture: Rc<Cell<Option<(usize, WorkMode)>>>,
    invalid: Rc<Cell<bool>>,
}
pub(super) const GROUP_NAMES: [&str; 8] = [
    "file",
    "edit",
    "playback",
    "subtitle",
    "timing",
    "view",
    "tools",
    "JavaScript",
];

pub(super) fn group(id: &str) -> usize {
    if id.starts_with("JSAction_") {
        return 7;
    }
    match id {
        "reload" | "open" | "new" | "project" | "save" | "media" | "properties" | "write"
        | "folder" | "close" | "translate" | "ref" | "ref2" | "as" | "exit" | "docx" => 0,
        "focus_all" | "focus_editor" | "clear_selection" | "redo" | "undo" | "find" | "again"
        | "goto" | "apply" | "paste_cursor" => 1,
        "before_one" | "before_end" | "selection_start" | "selection_end" | "loop_start"
        | "loop_end" | "play" | "stop" | "earlier" | "later" | "pause" | "loop" | "end"
        | "play_prev" | "play_current" | "play_next" => 2,
        "edge_start" | "edge_stop" | "edge_next" | "toggle_timing" | "delay" | "wave_add"
        | "wave_set" | "timing" | "cut_add" | "cut_remove" => 4,
        "wave_text" | "frame_cursor" | "frame_start" | "frame_stop" | "scroll_left"
        | "scroll_right" | "peak_forward" | "peak_back" | "cinema" | "video" | "follow"
        | "gain_up" | "gain_down" | "frames" | "refs" | "scene" | "silent" | "wave_vo2"
        | "speaker_bars" | "vertical" | "fn_view" => 5,
        "scan_cuts" | "selection_cut" | "spell_toggle" | "isolate" | "preferences" | "logs"
        | "speech" | "voices" | "js_check" | "about" | "preset" => 6,
        _ if id.starts_with("rate") => 2,
        _ if id.starts_with("tail_") || id.ends_with("_silence") || id == "toggle_overlap" => 4,
        _ if id.starts_with("ms_") || edge_shift(id).is_some() => 4,
        _ if id.starts_with("zoom_") => 5,
        _ => 3,
    }
}
fn assign(map: &mut Bindings, mode: WorkMode, id: &str, code: String) {
    if !code.is_empty() {
        for &(other, _, _) in &ACTIONS {
            if other != id && lookup(map, mode, other) == code {
                map.insert(slot(mode, other), String::new());
            }
        }
    }
    map.insert(slot(mode, id), code);
}
impl Draft {
    pub fn new(
        map: &Bindings,
        saved: &BTreeMap<String, Bindings>,
        w: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(w, cx).placeholder(tr("search_commands_or_shortcuts")));
        w.subscribe(
            &search,
            cx,
            |_, _: &gpui_kit::component::input::InputEvent, w, _| w.refresh(),
        )
        .detach();
        Self {
            saved: Rc::new(RefCell::new(saved.clone())),
            map: Rc::new(RefCell::new(map.clone())),
            search,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            capture: Rc::new(Cell::new(None)),
            invalid: Rc::new(Cell::new(false)),
        }
    }
    pub fn listening(&self) -> bool {
        self.capture.get().is_some()
    }
    fn press(&self, e: &KeyDownEvent, w: &mut Window, cx: &mut App) {
        let Some((i, mode)) = self.capture.get() else {
            return;
        };
        cx.stop_propagation();
        w.prevent_default();
        let k = &e.keystroke;
        let id = ACTIONS[i].0;
        if k.key == "backspace" && k.modifiers == Default::default() {
            self.map.borrow_mut().insert(slot(mode, id), String::new());
            self.capture.set(None);
            w.refresh();
            return;
        }
        let code = if cfg!(target_os = "macos")
            && k.modifiers.platform
            && k.modifiers.shift
            && k.key == "z"
        {
            "Ctrl+Y".to_owned()
        } else {
            chord(k)
        };
        let function = k
            .key
            .strip_prefix('f')
            .and_then(|v| v.parse::<u8>().ok())
            .is_some_and(|n| (1..=24).contains(&n));
        let command = cfg!(target_os = "macos") && k.modifiers.platform;
        if (k.modifiers.platform
            && (!command || k.modifiers.control || matches!(k.key.as_str(), "w" | "q" | "h" | ",")))
            || (k.modifiers.alt && !k.modifiers.shift && (k.modifiers.control || command))
            || (!function
                && !matches!(k.key.as_str(), "escape" | "delete")
                && !command
                && !k.modifiers.control
                && !k.modifiers.alt)
            || matches!(
                code.as_str(),
                "Alt+F4"
                    | "Alt+Tab"
                    | "Ctrl+C"
                    | "Ctrl+V"
                    | "Ctrl+A"
                    | "Ctrl+X"
                    | "Alt+Left"
                    | "Alt+Right"
                    | "Alt+Home"
                    | "Alt+End"
            )
        {
            self.invalid.set(true);
            w.refresh();
            return;
        }
        self.capture.set(None);
        let conflict = ACTIONS
            .iter()
            .find(|a| a.0 != id && lookup(&self.map.borrow(), mode, a.0) == code);
        if let Some((_, label, _)) = conflict {
            let map = self.map.clone();
            w.open_alert_dialog(cx, move |a, _, cx| {
                let map = map.clone();
                let code = code.clone();
                a.centered()
                    .confirm()
                    .title(commands::centered(tr("reassign_shortcut")))
                    .description(commands::centered(format!(
                        "{} → {}",
                        display_binding(&code),
                        tr(label)
                    )))
                    .footer(commands::footer(tr("assign"), Some(tr("cancel")), cx))
                    .on_ok(move |_, w, _| {
                        assign(&mut map.borrow_mut(), mode, id, code.clone());
                        w.refresh();
                        true
                    })
            });
        } else {
            assign(&mut self.map.borrow_mut(), mode, id, code);
        }
        w.refresh();
    }
    fn save(&self, w: &mut Window, cx: &mut App) {
        let name = cx.new(|cx| InputState::new(w, cx).placeholder(tr("preset_name")));
        let draft = self.clone();
        let bad = Rc::new(Cell::new(false));
        w.open_dialog(cx, move |d, _, cx| {
            let bad = bad.clone();
            let name = name.clone();
            let draft = draft.clone();
            d.centered()
                .title(commands::centered(tr("save_as_new_preset")))
                .child(Input::new(&name))
                .when(bad.get(), |d| {
                    d.child(tr("enter_an_unused_name"))
                })
                .child(tr(
                    "choose_a_unique_name_confirm_changes_in_preferences",
                ))
                .footer(commands::footer(tr("save"), Some(tr("cancel")), cx))
                .on_ok(move |_, w, cx| {
                    let label = name.read(cx).value().trim().to_owned();
                    if label.is_empty()
                        || BUILTINS.iter().any(|v| v.eq_ignore_ascii_case(&label))
                        || draft
                            .saved
                            .borrow()
                            .keys()
                            .any(|v| v.eq_ignore_ascii_case(&label))
                    {
                        bad.set(true);
                        w.refresh();
                        return false;
                    }
                    draft
                        .saved
                        .borrow_mut()
                        .insert(label, draft.map.borrow().clone());
                    w.refresh();
                    true
                })
        });
    }
    pub fn panel(&self, cx: &App) -> impl IntoElement + use<> {
        use WorkMode::*;
        use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
        let map = self.map.borrow();
        let query = self.search.read(cx).value().trim().to_lowercase();
        let hover = controls::overlay(cx, 0.14);
        let mut rows = Vec::new();
        for (g, title) in GROUP_NAMES.into_iter().enumerate() {
            let mut first = true;
            for (i, &(id, label, _)) in ACTIONS.iter().enumerate() {
                if group(id) != g {
                    continue;
                }
                let codes = [Normal, Timing, Edit].map(|m| display_binding(lookup(&map, m, id)));
                if !query.is_empty()
                    && !format!("{} {} {}", tr(label), id, codes.join(" "))
                        .to_lowercase()
                        .contains(&query)
                {
                    continue;
                }
                if first {
                    rows.push(div().py_1().font_weight(FontWeight::BOLD).child(tr(title)));
                    first = false
                }
                let stripe = rows.len() % 2 == 0;
                rows.push(
                    bar()
                        .when(stripe, |d| d.bg(controls::overlay(cx, 0.055)))
                        .child(div().flex_1().truncate().child(tr(label)))
                        .children([Normal, Timing, Edit].into_iter().enumerate().map(
                            |(j, mode)| {
                                let active = self.capture.get() == Some((i, mode));
                                let draft = self.clone();
                                let capture = self.capture.clone();
                                let code = &codes[j];
                                cell(
                                    if active {
                                        tr("press_keys").to_string()
                                    } else if code.is_empty() {
                                        "—".to_string()
                                    } else {
                                        code.clone()
                                    },
                                    132.,
                                )
                                .py_1()
                                .cursor_pointer()
                                .id(("assign", i * 3 + j))
                                .test_support()
                                .when(!active && code.is_empty(), |d| d.opacity(0.55))
                                .hover(move |d| d.bg(hover))
                                .when(active, |d| {
                                    d.bg(controls::overlay(cx, 0.2)).on_mouse_down_out(
                                        move |_, w, _| {
                                            capture.set(None);
                                            w.refresh()
                                        },
                                    )
                                })
                                .on_click(move |_, w, cx| {
                                    draft.invalid.set(false);
                                    draft.capture.set(Some((i, mode)));
                                    w.focus(&draft.focus, cx);
                                    w.refresh()
                                })
                            },
                        )),
                );
            }
        }
        let mut sets = BUILTINS
            .iter()
            .enumerate()
            .map(|(i, name)| (name.to_string(), preset(i)))
            .collect::<Vec<_>>();
        sets.extend(self.saved.borrow().clone());
        let current = sets
            .iter()
            .find(|(_, v)| v == &*map)
            .map(|(n, _)| n.clone())
            .unwrap_or_else(|| tr("custom").into());
        let draft = self.clone();
        let save = self.clone();
        let reset = self.map.clone();
        let target = self.map.clone();

        let dropdown = controls::dropdown("keys-preset", current, false, cx)
            .w(px(175.))
            .dropdown_menu(move |mut m, _, _| {
                for (name, v) in &sets {
                    let target = target.clone();
                    let value = v.clone();
                    m = m.item(PopupMenuItem::new(name.clone()).on_click(move |_, w, _| {
                        target.replace(value.clone());
                        w.refresh()
                    }));
                }
                m.scrollable(true).max_h(px(300.))
            });
        let save_button = ui_button("save-keys", cx)
            .label(tr("save_as"))
            .on_click(move |_, w, cx| save.save(w, cx));
        let restore = ui_button("reset-keys", cx)
            .label(tr("restore_defaults"))
            .on_click(move |_, w, _| {
                reset.replace(preset(0));
                w.refresh()
            });
        let hint = if self.invalid.get() {
            tr("choose_another_key_combination")
        } else {
            tr(
                "click_a_cell_and_press_a_ctrl_alt",
            )
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_1()
            .track_focus(&self.focus)
            .capture_key_down(move |e, w, cx| draft.press(e, w, cx))
            .child(
                bar()
                    .child(div().flex_1().child(Input::new(&self.search)))
                    .child(dropdown)
                    .child(save_button)
                    .child(restore),
            )
            .child(div().text_sm().child(hint))
            .child(
                bar()
                    .child(div().flex_1())
                    .pr(px(16.))
                    .children(["Normal", "Timing", "Edit"].map(|v| cell(v, 132.))),
            )
            .child(controls::scroll_column(
                div()
                    .id("prefs-bindings")
                    .track_scroll(&self.scroll)
                    .h_full()
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows), &self.scroll,
            ).flex_1().min_h_0())
    }
}
#[cfg(test)]
mod tests {
    use super::{ACTIONS, BTreeMap, WorkMode, lookup};

    #[test]
    fn baguette_screenshot() {
        let map = super::preset(2);
        for (id, key) in [
            ("JSAction_addsharp", ""),
            ("JSAction_split_line", "Ctrl+E"),
            ("JSAction_typos", "Ctrl+H"),
            ("peak_forward", "Ctrl+Shift+F"),
            ("peak_back", "Ctrl+Shift+B"),
            ("tail_+50", ""),
            ("wrap", ""),
        ] {
            assert_eq!(lookup(&map, WorkMode::Normal, id), key);
            assert_eq!(lookup(&map, WorkMode::Timing, id), "");
        }
    }
    #[test]
    fn legacy_sets() {
        use WorkMode::*;
        for n in 0..4 {
            let mut map = super::preset(n);
            for mode in [Normal, Timing, Edit] {
                let mut used = std::collections::BTreeSet::new();
                for (id, _, _) in ACTIONS {
                    let key = lookup(&map, mode, id);
                    assert!(key.is_empty() || used.insert(key), "{n} {id} {key}");
                }
                if mode == Timing {
                    assert_eq!(used.len(), 6)
                }
            }
            assert_eq!(lookup(&map, Normal, "clear_selection"), "F7");
            assert_eq!(
                lookup(&map, Normal, "wrap"),
                if n == 3 { "Delete" } else { "" }
            );
            assert_eq!(
                lookup(&map, Normal, "JSAction_Perfect"),
                if n == 0 || n == 2 { "Ctrl+P" } else { "" }
            );
            super::assign(&mut map, Normal, "open", "Ctrl+S".into());
            assert_eq!(lookup(&map, Normal, "save"), "");
            assert_eq!(lookup(&map, Timing, "save"), "Ctrl+S");
        }
    }
    #[test]
    fn modes_and_frame_steps() {
        use super::{WorkMode::*, frame_step, lookup, slot};
        let mut map = BTreeMap::new();
        map.insert(slot(Timing, "play"), "F2".into());
        map.insert(slot(Edit, "play"), String::new());
        assert_eq!(lookup(&map, Normal, "play"), "F1");
        assert_eq!(lookup(&map, Timing, "play"), "F2");
        assert_eq!(lookup(&map, Edit, "play"), "");
        assert_eq!(frame_step(0, -5, (25, 1)), 0);
        assert_eq!(frame_step(1000, 1, (25, 1)), 1040);
        let mut ms = 0;
        for _ in 0..30 {
            ms = frame_step(ms, 1, (30000, 1001));
        }
        assert_eq!(ms, 1001);
        assert_eq!(frame_step(1019, 2, (25, 1)), 1080);
        assert_eq!(frame_step(1021, -5, (25, 1)), 840);
        assert_eq!(frame_step(1001, 5, (24000, 1001)), 1210);
        assert_eq!(frame_step(1210, -5, (24000, 1001)), 1001);
        assert_eq!(super::edge_shift("stop"), None);
        assert_eq!(super::edge_shift("start-10"), Some((false, -2)));
        assert_eq!(super::edge_shift("stop+100"), Some((true, 5)));
    }
    #[test]
    fn default_bindings() {
        let map = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        for (id, _, _) in ACTIONS {
            let key = lookup(&map, WorkMode::Normal, id);
            assert!(key.is_empty() || used.insert(key), "{key}");
        }
        for (id, key) in [
            ("new", "Ctrl+N"),
            ("project", "Ctrl+O"),
            ("save", "Ctrl+S"),
            ("undo", "Ctrl+Z"),
            ("redo", "Ctrl+Y"),
            ("find", "Ctrl+F"),
            ("again", "F3"),
            ("goto", "Ctrl+G"),
            ("delay", "Ctrl+D"),
            ("cinema", "F11"),
            ("play", "F1"),
            ("play_prev", "F5"),
            ("play_next", "F6"),
            ("pause", "Escape"),
            ("wave_add", "Ctrl+W"),
            ("split_cursor", "Alt+A"),
            ("start-frame", "Ctrl+J"),
            ("start+frame", "Ctrl+K"),
            ("stop-frame", "Ctrl+Shift+J"),
            ("stop+frame", "Ctrl+Shift+K"),
        ] {
            assert_eq!(lookup(&map, WorkMode::Normal, id), key)
        }
    }
}

impl Editor {
    pub fn can_time(&self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        self.nav.mode.timing()
            && self.prefs.timing_space != 0
            && self.playhead.is_some()
            && self.nav.range.is_some()
            && self.list_focus.is_focused(w)
            && !self.dialog
            && !self.modal()
            && !w.has_active_dialog(cx)
            && self.drag.is_none()
    }

    pub fn finish_timing(&mut self, start: u64, end: u64, w: &mut Window, cx: &mut Context<Self>) {
        let edit = self.prefs.timing_space == 2;
        if end <= start || (!edit && end - start <= 400) {
            self.message = tr("hold_space_for_more_than_400_ms").into();
            return;
        }
        let (a, b) = if self.ass.is_none()
            && let Some(rate) = self.streams.fps
        {
            rate.align(start, end)
        } else {
            (start, end)
        };
        if b.saturating_add(self.tc) >= 36_000_000_000 || (self.ass.is_some() && b - a < 10) {
            self.message = tr("invalid_value").into();
            return;
        }
        let Some(i) = list_edit::timing_slot(
            &self.rows,
            edit.then_some(self.index),
            a,
            b,
            self.prefs.rules.gap_ms(self.streams.fps.map(|r| r.ratio())),
        ) else {
            self.message = tr("check_the_current_subtitle_and_gaps_to_adjacent").into();
            return;
        };
        // Timing by ear must not interrupt the running player.
        self.record_undo();
        if edit {
            self.rows[i].0 = a;
            self.rows[i].1 = b;
            self.index = (i + 1).min(self.rows.len() - 1);
        } else {
            let event = self.ass.as_ref().map(Ass::blank_event);
            self.rows
                .insert(i, Cue(a, b, self.prefs.rules.text.clone(), event));
            self.index = i;
        }
        self.video.invalidate();
        self.selection = Default::default();
        self.timeline.selection = None;
        self.load(w, cx);
        self.refresh_filter();
        self.scroll_row(self.index);
        self.message = format!(
            "#{}  {} – {}",
            i + 1,
            self.display_time(a),
            self.display_time(b)
        );
    }
}
