use super::GROUPS;
use crate::keys;
use gpui_kit::{AssetSource, assets::IconName};
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

pub(super) const CLOCK: &str = "toolbar.clock";
pub(super) const LOWER: &str = "toolbar.lower";
pub(super) const AUDIO: &str = "toolbar.audio";
pub(super) const CHANNELS: &str = "toolbar.channels";
pub(super) const FILTER: &str = "toolbar.filter";
pub(super) const SHOTS: &str = "toolbar.shots";
const MENUS: [&str; 4] = [AUDIO, CHANNELS, FILTER, SHOTS];
pub(super) const DEFAULT: &[&str] = &[
    AUDIO,
    CHANNELS,
    FILTER,
    SHOTS,
    "fn_view",
    LOWER,
    "prev",
    "play",
    "end",
    "stop",
    "loop",
    "next",
    "zoom_in",
    "zoom_out",
    "zoom_cue",
    "zoom_reset",
    "vertical",
    "gain_down",
    "gain_up",
    "earlier",
    "later",
    "follow",
    "speaker_bars",
    "video",
    "cinema",
    CLOCK,
    "timing",
    "js_check",
    "preferences",
];

#[derive(Clone, Copy)]
pub(super) struct Tool {
    pub id: &'static str,
    pub label: &'static str,
    pub symbol: &'static [u8],
    pub group: usize,
}

// Bundle only the additional Kit icons used by this catalog.
macro_rules! symbols {
    ($($icon:ident => $pattern:pat),+ $(,)?) => {
        gpui_kit::assets::icon_assets!(Symbols, [$($icon),+]);
        fn symbol(id: &str) -> &'static [u8] {
            let name = match id {
                $($pattern => IconName::$icon,)+
                _ => IconName::Info,
            };
            match Symbols.load(&name.path()) {
                Ok(Some(std::borrow::Cow::Borrowed(bytes))) => bytes,
                _ => unreachable!("missing bundled icon for {id}"),
            }
        }
    };
}

symbols! {
    FilePlus => "new",
    FileText => "open",
    FolderOpen => "project",
    FolderCog => "properties",
    Folder => "folder",
    Save => "save",
    SaveAll => "write",
    FilePenLine => "as",
    FolderInput => "media",
    FileX => "close",
    LogOut => "exit",
    Languages => "translate",
    BookOpen => "ref",
    BookOpenCheck => "ref2",
    BookCopy => "refs",
    FileDown => "docx",
    Download => "preset",
    RefreshCw => "reload",
    Undo => "undo",
    Redo => "redo",
    Search => "find",
    SearchCheck => "again",
    LocateFixed => "goto",
    Clock => "delay",
    Check => "apply",
    ListPlus => "add",
    ListStart => "before",
    Trash => "remove",
    Timer => "frames" | "ms_start+10" | "ms_start+100" | "ms_stop+10" | "ms_stop+100",
    Pause => "pause",
    StepBack => "play_prev",
    StepForward => "play_next",
    CirclePlay => "play_current",
    Scissors => "split_cursor",
    SquarePlus => "wave_add",
    TimerReset => "wave_set",
    ArrowLeftToLine => "start-frame" | "start-10" | "start-100",
    ArrowRightFromLine => "start+frame" | "start+10" | "start+100",
    ArrowLeftFromLine => "stop-frame" | "stop-10" | "stop-100",
    ArrowRightToLine => "stop+frame" | "stop+10" | "stop+100",
    Gauge => "rate60" | "rate70" | "rate80" | "rate90" | "rate100",
    Clapperboard => "scene",
    VolumeX => "silent",
    Rows2 => "wave_vo2",
    ScrollText => "logs",
    Speech => "speech",
    Users => "voices",
    ListCollapse => "join_all",
    Merge => "merge_sentences",
    Split => "split_dialogs",
    Info => "about",
    Film => "cut_add",
    VideoOff => "cut_remove",
    ScanLine => "wrap",
    Music => "marker",
    ClipboardPaste => "paste_cursor",
    CopyPlus => "vo_create",
    MessagesSquare => "dialog",
    WandSparkles => "fix",
    Eraser => "strip",
    BetweenHorizontalStart => "join",
    MicVocal => "karaoke",
    MicOff => "clear_k",
    Combine => "merge",
    Italic => "italic",
    Bold => "bold",
    Underline => "underline",
    Palette => "style0",
    Type => "style1",
    ArrowUpLeft => "style2",
    ArrowUp => "style3",
    ArrowUpRight => "style4",
    ArrowDownLeft => "style5",
    ArrowDown => "style6",
    ArrowDownRight => "style7",
    ArrowLeft => "style8",
    Dot => "style9",
    ArrowRight => "style10",
    CaseLower => "style11",
    CaseUpper => "style12",
    CaseSensitive => "style13",
    SquareDashed => "clear_selection",
    LassoSelect => "focus_all",
    Watch => "toggle_timing",
    SpellCheck => "spell_toggle",
    FoldVertical => "merge_next",
    UnfoldVertical => "merge_prev",
    ScanSearch => "selection_cut",
    AudioLines => "isolate",
    Captions => "wave_text" | "fn_view",
    MousePointer2 => "tail_cursor",
    SkipBack => "prev_silence",
    SkipForward => "next_silence",
    ShieldCheck => "toggle_overlap",
    MoveLeft => "tail_-10" | "tail_-50" | "tail_-100" | "tail_-200",
    MoveRight => "tail_+10" | "tail_+50" | "tail_+100" | "tail_+200",
    Scan => "scan_cuts",
    TextCursorInput => "focus_editor",
    ChartNoAxesCombined => "peak_forward" | "peak_back",
    ChevronLeft => "scroll_left",
    ChevronRight => "scroll_right",
    Image => "frame_cursor",
    PanelLeft => "frame_start",
    PanelRight => "frame_stop",
    PanelLeftOpen => "edge_start",
    PanelRightOpen => "edge_stop",
    ListEnd => "edge_next",
    Rewind => "before_one",
    RotateCcwClock => "before_end",
    Play => "selection_start" | "selection_end",
    Repeat => "loop_start" | "loop_end",
    TimerOff => "ms_start-10" | "ms_start-100" | "ms_stop-10" | "ms_stop-100",
    Rabbit => "JSAction_aBitFast",
    ThumbsUp => "JSAction_Good",
    Star => "JSAction_Perfect",
    EyeOff => "JSAction_MaskText",
    MousePointerClick => "JSAction_MoveNextToAudioCursor",
    TextAlignJustify => "JSAction_NormalizeTimings",
    ChartColumn => "JSAction_QuickStats",
    Minus => "JSAction_OneLineText",
    ScissorsLineDashed => "JSAction_SplitAtCursor",
    ALargeSmall => "JSAction_ToggleCase",
    MessageSquare => "JSAction_ToggleDialogue",
    ChevronsLeft => "JSAction_EarlierSync",
    ChevronsRight => "JSAction_LaterSync",
    RotateCcw => "JSAction_Resync1",
    RotateCw => "JSAction_Resync2",
    TextWrap => "JSAction_split_line",
    SpellCheck2 => "JSAction_typos",
    Hash => "JSAction_addsharp",
    Tags => "JSAction_remove_tag",
}

pub(super) static TOOLS: LazyLock<HashMap<&'static str, Tool>> = LazyLock::new(|| {
    keys::ACTIONS
        .iter()
        .map(|&(id, name, _)| {
            let (_, symbol, label) = GROUPS
                .iter()
                .flat_map(|group| group.iter())
                .copied()
                .find(|t| t.0 == id)
                .unwrap_or_else(|| (id, symbol(id), name));
            (
                id,
                Tool {
                    id,
                    label,
                    symbol,
                    group: keys::group(id),
                },
            )
        })
        .collect()
});

pub(super) fn visible<'a>(
    saved: Option<&'a [&'static str]>,
    hidden: &'a BTreeSet<String>,
) -> impl Iterator<Item = &'static str> + 'a {
    saved
        .unwrap_or(DEFAULT)
        .iter()
        .copied()
        .filter(move |&id| saved.is_some() || id == CLOCK || !hidden.contains(id))
}

// Normalize persisted identifiers once at load time, not on every playback frame.
pub(crate) fn restore(saved: &[String]) -> Vec<&'static str> {
    let mut seen = BTreeSet::new();
    let mut order = Vec::new();
    for key in saved {
        let id = if key == LOWER {
            LOWER
        } else if key == CLOCK {
            CLOCK
        } else if let Some(&menu) = MENUS.iter().find(|&&id| id == key) {
            menu
        } else if let Some(tool) = TOOLS.get(key.as_str()) {
            tool.id
        } else {
            continue;
        };
        if seen.insert(id) {
            order.push(id);
        }
    }
    if !seen.contains(LOWER) {
        // Old layouts stored only the lower toolbar. Move an existing FN selector
        // upstairs without resurrecting commands the user removed.
        order.retain(|&id| id != "fn_view");
        order.insert(0, LOWER);
        if seen.contains("fn_view") {
            order.insert(0, "fn_view");
        }
    }
    // Previously fixed controls are always present, like the clock.
    order.splice(0..0, MENUS.into_iter().filter(|id| !seen.contains(id)));
    if !seen.contains(CLOCK) {
        order.push(CLOCK);
    }
    order
}

pub(super) fn bars<'a>(order: &'a [&'static str]) -> (&'a [&'static str], &'a [&'static str]) {
    match order.iter().position(|&id| id == LOWER) {
        Some(i) => (&order[..i], &order[i + 1..]),
        None => (&[], order),
    }
}

pub(super) fn append_to(order: &mut Vec<&'static str>, from: &str, upper: bool) {
    if let Some(i) = order.iter().position(|&id| id == from) {
        let item = order.remove(i);
        let at = if upper {
            bars(order).0.len()
        } else {
            order.len()
        };
        order.insert(at, item);
    }
}

pub(super) fn reorder(order: &mut Vec<&'static str>, from: &str, to: &str) {
    let index = |id: &str| order.iter().position(|&x| x == id);
    if let (Some(a), Some(b)) = (index(from), index(to)) {
        let item = order.remove(a);
        order.insert(b, item);
    }
}

pub(super) fn toggle(order: &mut Vec<&'static str>, id: &'static str) {
    if id == CLOCK {
        return;
    }
    if let Some(i) = order.iter().position(|&x| x == id) {
        order.remove(i);
    } else {
        let at = if id == "fn_view" {
            bars(order).0.len()
        } else {
            order
                .iter()
                .rposition(|&x| x == CLOCK)
                .filter(|&i| i >= bars(order).0.len())
                .unwrap_or(order.len())
        };
        order.insert(at, id);
    }
}

// Distinguish variants that share an icon at toolbar size.
pub(super) fn badge(id: &str) -> &'static str {
    match id {
        "fn_view" => "FN",
        "start-frame" | "stop-frame" => "−1",
        "start+frame" | "stop+frame" => "+1",
        "start-10" | "stop-10" => "−2",
        "start+10" | "stop+10" => "+2",
        "start-100" | "stop-100" => "−5",
        "start+100" | "stop+100" => "+5",
        "rate60" => "60%",
        "rate70" => "70%",
        "rate80" => "80%",
        "rate90" => "90%",
        "rate100" => "100%",
        "tail_-10" => "−10",
        "tail_+10" => "+10",
        "tail_-50" => "−50",
        "tail_+50" => "+50",
        "tail_-100" => "−100",
        "tail_+100" => "+100",
        "tail_-200" => "−200",
        "tail_+200" => "+200",
        "ms_start+10" => "⏐+10",
        "ms_start-10" => "⏐−10",
        "ms_start+100" => "⏐+100",
        "ms_start-100" => "⏐−100",
        "ms_stop+10" => "+10⏐",
        "ms_stop-10" => "−10⏐",
        "ms_stop+100" => "+100⏐",
        "ms_stop-100" => "−100⏐",
        "peak_forward" => "→",
        "peak_back" => "←",
        "selection_start" | "loop_start" => "↤",
        "selection_end" | "loop_end" => "↦",
        _ => "",
    }
}

pub(super) fn tile_badge(id: &str) -> &'static str {
    match badge(id) {
        value if value.ends_with('%') => "",
        value => value,
    }
}

pub(super) fn tile_width(width: f32) -> f32 {
    let room = (width - 56.).max(1.);
    let columns = (room / 132.).floor().max(1.);
    (room / columns - 6.).floor().max(1.)
}

#[cfg(test)]
mod tests {
    use super::{CLOCK, DEFAULT, LOWER, TOOLS, reorder, restore, toggle, visible};
    use std::collections::BTreeSet;
    #[test]
    fn catalog_and_legacy_visibility() {
        assert_eq!(TOOLS.len(), crate::keys::ACTIONS.len());
        assert!(
            TOOLS
                .values()
                .all(|t| t.group < crate::keys::GROUP_NAMES.len() && !t.symbol.is_empty())
        );
        assert!(DEFAULT.iter().all(|&id| super::MENUS.contains(&id)
            || id == LOWER
            || id == CLOCK
            || TOOLS.contains_key(id)));
        let hidden = BTreeSet::from(["play".to_owned(), "gain_up".to_owned()]);
        let order: Vec<_> = visible(None, &hidden).collect();
        assert!(!order.contains(&"play") && !order.contains(&"gain_up"));
        assert!(order.contains(&"preferences") && order.contains(&"gain_down"));
    }
    #[test]
    fn tile_badges_hide_only_speed_percentages() {
        for rate in [60, 70, 80, 90, 100] {
            let id = format!("rate{rate}");
            assert_eq!(super::badge(&id), format!("{rate}%"));
            assert_eq!(super::tile_badge(&id), "");
        }
        assert_eq!(super::tile_badge("selection_start"), "↤");
        assert_eq!(super::tile_badge("start+frame"), "+1");
    }
    #[test]
    fn tile_widths_follow_window() {
        for width in 240..=2560 {
            let room = width as f32 - 56.;
            let cols = (room / 132.).floor().max(1.);
            let tile = super::tile_width(width as f32);
            assert!(tile >= 126. && (tile + 6.) * cols <= room);
        }
    }
    #[test]
    fn two_bars_and_migration() {
        use super::{append_to, bars};
        assert_eq!(bars(DEFAULT).0, [&super::MENUS[..], &["fn_view"]].concat());
        let mut order = restore(&["play".into(), "fn_view".into()]);
        assert_eq!(order.drain(..4).collect::<Vec<_>>(), super::MENUS);
        assert_eq!(order, ["fn_view", LOWER, "play", CLOCK]);
        append_to(&mut order, "fn_view", false);
        assert!(bars(&order).0.is_empty());
        append_to(&mut order, "play", true);
        reorder(&mut order, CLOCK, "play");
        assert_eq!(order, [CLOCK, "play", LOWER, "fn_view"]);
        toggle(&mut order, "save");
        assert_eq!(bars(&order).1, ["fn_view", "save"]);
        order.extend(super::MENUS);
        let saved: Vec<_> = order.iter().map(|id| id.to_string()).collect();
        assert_eq!(restore(&saved), order);
    }

    #[test]
    fn move_menus_between_bars() {
        use super::{AUDIO, CHANNELS, FILTER, SHOTS, append_to, bars};
        let mut order = restore(&["fn_view".into(), LOWER.into(), "play".into()]);
        assert_eq!(bars(&order).0, [AUDIO, CHANNELS, FILTER, SHOTS, "fn_view"]);
        append_to(&mut order, AUDIO, false);
        reorder(&mut order, SHOTS, CHANNELS);
        reorder(&mut order, FILTER, "play");
        assert_eq!(bars(&order).0, [SHOTS, CHANNELS, "fn_view"]);
        assert_eq!(bars(&order).1, ["play", FILTER, CLOCK, AUDIO]);
        let mut saved: Vec<_> = order.iter().map(|id| id.to_string()).collect();
        saved.push(AUDIO.into());
        assert_eq!(restore(&saved), order);
    }

    #[test]
    fn custom_order_round_trip() {
        let mut order = vec![LOWER, "play", CLOCK, "preferences"];
        toggle(&mut order, "save");
        reorder(&mut order, "preferences", "play");
        reorder(&mut order, "save", CLOCK);
        assert_eq!(order, [LOWER, "preferences", "play", CLOCK, "save"]);
        toggle(&mut order, "play");
        order.extend(super::MENUS);
        let mut saved: Vec<_> = order.iter().map(|id| id.to_string()).collect();
        saved.extend(["obsolete".to_owned(), "save".to_owned()]);
        assert_eq!(restore(&saved), order);
        assert_eq!(restore(&[]), [&super::MENUS[..], &[LOWER, CLOCK]].concat());
    }
}
