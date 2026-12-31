use super::Cue;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Selection {
    // An empty set means the active row alone.
    pub rows: BTreeSet<usize>,
    pub dragging: bool,
}
impl Selection {
    pub fn contains(&self, active: usize, i: usize) -> bool {
        if self.rows.is_empty() {
            i == active
        } else {
            self.rows.contains(&i)
        }
    }
    pub fn targets(&self, active: usize) -> BTreeSet<usize> {
        if self.rows.is_empty() {
            BTreeSet::from([active])
        } else {
            self.rows.clone()
        }
    }
    pub fn toggle(&mut self, active: usize, i: usize) {
        self.rows = self.targets(active);
        if !self.rows.insert(i) && self.rows.len() > 1 {
            self.rows.remove(&i);
        }
    }
    pub fn visible_range(&mut self, anchor: usize, i: usize, visible: Option<&[usize]>) {
        if let Some(ids) = visible {
            let range = anchor.min(i)..=anchor.max(i);
            self.rows = ids.iter().copied().filter(|n| range.contains(n)).collect();
        } else {
            self.range(anchor, i);
        }
    }
    pub fn range(&mut self, anchor: usize, i: usize) {
        self.rows = (anchor.min(i)..=anchor.max(i)).collect();
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Edit {
    Delete,
    JoinLines,
    JoinAll,
    MergeSentences,
    Split,
    SplitAll,
    ToggleTop,
    Merge,
    Dialog,
    Delay,
    Fix,
    Style(char),
    Position(u8),
    Lower,
    Upper,
    Title,
    Strip,
    Karaoke,
    Clear,
}

fn wrap(text: &str, kind: char, ass: bool) -> String {
    match (kind, ass) {
        ('c', false) => format!(r##"<font color="#FFFFFF">{text}</font>"##),
        ('s', false) => format!(r#"<font size="16">{text}</font>"#),
        ('c', true) => format!(r"{{\1c&HFFFFFF&}}{text}{{\1c}}"),
        ('s', true) => format!(r"{{\fs16}}{text}{{\fs}}"),
        (_, true) => format!(r"{{\{kind}1}}{text}{{\{kind}0}}"),
        _ => format!("<{kind}>{text}</{kind}>"),
    }
}

// Keep markup intact when changing case or splitting karaoke syllables.
pub(super) fn tokens(mut text: &str, mut visit: impl FnMut(&str, bool)) {
    while !text.is_empty() {
        let n = text.find(['{', '<']).unwrap_or(text.len());
        if n > 0 {
            visit(&text[..n], false);
            text = &text[n..];
            continue;
        }
        let end = if text.starts_with('{') { '}' } else { '>' };
        if let Some(i) = text.find(end) {
            visit(&text[..=i], true);
            text = &text[i + 1..]
        } else {
            visit(&text[..1], false);
            text = &text[1..]
        }
    }
}

fn filter_tags(text: &str, position: bool) -> String {
    let mut out = String::new();
    tokens(text, |s, tag| {
        if !tag || !s.starts_with("{\\") {
            out.push_str(s);
            return;
        }
        let mut kept = String::new();
        for part in s[2..s.len() - 1].split('\\') {
            let remove = if position {
                part.strip_prefix("an")
                    .is_some_and(|n| matches!(n.parse::<u8>(), Ok(1..=9)))
            } else {
                ["kf", "ko", "k", "K"].iter().any(|prefix| {
                    part.strip_prefix(*prefix)
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                })
            };
            if !remove {
                kept.push('\\');
                kept.push_str(part)
            }
        }
        if !kept.is_empty() {
            out.push('{');
            out.push_str(&kept);
            out.push('}')
        }
    });
    out
}

fn karaoke(text: &str, ms: u64) -> String {
    let clean = filter_tags(text, false);
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut len = 0u64;
    tokens(&clean, |s, tag| {
        if tag {
            part.push_str(s);
            return;
        }
        for c in s.chars() {
            if c != '/' {
                part.push(c);
                if !matches!(c, '\n' | '\r') {
                    len += c.len_utf16() as u64
                }
            }
            if matches!(c, ' ' | '\n' | '/') && len > 0 {
                parts.push((std::mem::take(&mut part), len));
                len = 0;
            }
        }
    });
    parts.push((part, len));
    let total = parts.iter().map(|p| p.1).sum::<u64>();
    if total == 0 {
        return clean;
    }
    let mut result = String::new();
    let (mut elapsed, mut used) = (0, 0);
    for (word, n) in parts {
        if n > 0 {
            used += n;
            let end = (ms as u128 * used as u128 + 5 * total as u128) / (10 * total as u128);
            result.push_str(&format!(r"{{\k{}}}", end - elapsed));
            elapsed = end;
        }
        result.push_str(&word);
    }
    result
}

fn transform(text: &str, edit: Edit, ass: bool, ms: u64) -> String {
    use Edit::*;
    match edit {
        JoinLines | JoinAll => text
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        ToggleTop => {
            let stripped = filter_tags(text, true);
            if super::metrics::lines(text, |_| None).top {
                stripped
            } else {
                format!(r"{{\an8}}{stripped}")
            }
        }
        Style(c) => wrap(text, c, ass),
        Position(n) => format!(r"{{\an{n}}}{}", filter_tags(text, true)),
        Karaoke => karaoke(text, ms),
        Clear => filter_tags(text, false),
        _ => {
            let mut out = String::new();
            let mut start = true;
            tokens(text, |s, tag| {
                if tag {
                    if edit != Strip {
                        out.push_str(s)
                    }
                    return;
                }
                match edit {
                    Upper => out.push_str(&s.to_uppercase()),
                    Lower => out.push_str(&s.to_lowercase()),
                    Title => {
                        for c in s.chars() {
                            if start {
                                out.extend(c.to_uppercase())
                            } else {
                                out.extend(c.to_lowercase())
                            }
                            start = c.is_whitespace();
                        }
                    }
                    Fix => {
                        for c in s.chars() {
                            if matches!(c, ' ' | '\t') {
                                if !out.is_empty() && !out.ends_with([' ', '\n']) {
                                    out.push(' ')
                                }
                            } else {
                                if matches!(c, ',' | '.' | '!' | '?' | ';' | ':' | '\n')
                                    && out.ends_with(' ')
                                {
                                    out.pop();
                                }
                                out.push(c)
                            }
                        }
                    }
                    _ => out.push_str(s),
                }
            });
            if edit == Fix {
                out = out
                    .lines()
                    .filter(|s| !s.trim().is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .to_owned()
            }
            out
        }
    }
}

#[cfg(test)]
fn apply(rows: &mut Vec<Cue>, ids: &BTreeSet<usize>, edit: Edit, ass: bool) -> Option<usize> {
    apply_track(rows, ids, edit, ass, crate::wave_track::Track(None))
}

pub fn apply_track(
    rows: &mut Vec<Cue>,
    ids: &BTreeSet<usize>,
    edit: Edit,
    ass: bool,
    track: crate::wave_track::Track,
) -> Option<usize> {
    use Edit::*;
    let first = *ids.first()?;
    if *ids.last()? >= rows.len() {
        return None;
    }
    match edit {
        Delete | Merge | Dialog => {
            if edit != Delete {
                if ids.len() < 2
                    || ids
                        .iter()
                        .any(|&i| rows[i].delivery() != rows[first].delivery())
                {
                    return None;
                }
                let mut lines = Vec::new();
                let mut end = rows[first].1;
                for &i in ids {
                    let row = &rows[i];
                    end = end.max(row.1);
                    lines.push(if edit == Dialog {
                        format!("- {}", row.2)
                    } else {
                        row.2.clone()
                    });
                }
                rows[first].1 = end;
                rows[first].2 = lines.join("\n").trim().to_owned();
            }
            let mut i = 0;
            rows.retain(|_| {
                let keep = !ids.contains(&i) || (edit != Delete && i == first);
                i += 1;
                keep
            });
        }
        _ => {
            for &i in ids {
                let next = if edit == Fix {
                    track.next(rows, i).map(|j| rows[j].0)
                } else {
                    None
                };
                let row = &mut rows[i];
                row.2 = transform(&row.2, edit, ass, row.1 - row.0);
                if edit == Fix {
                    if let Some(t) = next {
                        if t >= row.0 + if ass { 10 } else { 1 } && t < row.1 && row.1 - t <= 100 {
                            row.1 = t
                        }
                    }
                }
            }
        }
    }
    Some(first.min(rows.len().saturating_sub(1)))
}

#[cfg(test)]
mod tests {
    use super::{Edit::*, Selection, apply, transform};
    use crate::srt::Cue;
    #[test]
    fn selection() {
        let mut s = Selection::default();
        s.range(4, 1);
        s.toggle(4, 2);
        assert_eq!(s.rows.into_iter().collect::<Vec<_>>(), [1, 3, 4]);
    }
    #[test]
    fn merge_skips_hidden_and_protects_shared_cues() {
        let mut rows = vec![
            Cue(0, 1000, "A".into(), None),
            Cue(100, 300, "Sign".into(), None),
            Cue(1100, 2000, "B".into(), None),
        ];
        rows[1].ensure_actor().delivery = crate::srt::Delivery::ForcedOnly;
        let original = rows.clone();
        assert_eq!(apply(&mut rows, &[0, 1].into(), Merge, false), None);
        assert_eq!(rows, original);
        apply(&mut rows, &[0, 2].into(), Merge, false);
        assert_eq!(rows[0].2, "A\nB");
        assert_eq!(rows[1], original[1]);
    }
    #[test]
    fn merges() {
        let rows = vec![
            Cue(1, 5000, "A".into(), None),
            Cue(2, 3, "B".into(), None),
            Cue(4, 1000, "C".into(), None),
        ];
        for (op, t) in [(Dialog, "- A\n- C"), (Merge, "A\nC")] {
            let mut copy = rows.clone();
            apply(&mut copy, &[0, 2].into(), op, false);
            assert_eq!(copy, [Cue(1, 5000, t.into(), None), rows[1].clone()]);
        }
        let mut copy = rows.clone();
        assert_eq!(apply(&mut copy, &[0, 1, 2].into(), Delete, false), Some(0));
        assert!(copy.is_empty());
        let mut copy = rows.clone();
        apply(&mut copy, &[0, 2].into(), Delete, false);
        assert_eq!(copy, [rows[1].clone()]);
    }
    #[test]
    fn styles() {
        let run = |op| transform(r"{\an2\i1}żÓŁĆ <b>abc</b>", op, true, 1000);
        assert_eq!(run(Title), r"{\an2\i1}Żółć <b>Abc</b>");
        assert_eq!(run(Strip), "żÓŁĆ abc");
        assert_eq!(run(Position(8)), r"{\an8}{\i1}żÓŁĆ <b>abc</b>");
        assert_eq!(transform("a", Style('b'), true, 0), r"{\b1}a{\b0}");
        assert_eq!(transform("a", Style('i'), false, 0), "<i>a</i>");
    }
    #[test]
    fn merge_ass_roundtrip() {
        let data = "[Events]\nFormat: Start, End, Style, Name, Text\nDialogue: 0:00:01.00,0:00:02.00,First,Anna,A\nDialogue: 0:00:02.10,0:00:03.00,Second,Bob,B";
        let (doc, mut rows) = crate::Ass::parse(data).unwrap();
        apply(&mut rows, &[0, 1].into(), Dialog, true);
        let (_, read) = crate::Ass::parse(&doc.encode(&rows)).unwrap();
        assert_eq!(read[0].2, "- A\n- B");
        assert_eq!(read[0].1, 3000);
        let event = read[0].3.as_ref().unwrap();
        assert_eq!((&*event.style, &*event.actor), ("First", "Anna"));
    }
    #[test]
    fn position_and_join() {
        let input = r"{\i1\an8}a";
        assert_eq!(transform(input, ToggleTop, true, 0), r"{\i1}a");
        assert_eq!(transform("a", ToggleTop, false, 0), r"{\an8}a");
        assert_eq!(transform("a  \n b", JoinLines, false, 0), "a b");
    }
    #[test]
    fn join_all_preserves_times() {
        let mut rows = vec![
            Cue(1, 10, "A\nB".into(), None),
            Cue(12, 20, "C\nD".into(), None),
        ];
        apply(&mut rows, &[0, 1].into_iter().collect(), JoinAll, false);
        assert_eq!(
            rows,
            vec![
                Cue(1, 10, "A B".into(), None),
                Cue(12, 20, "C D".into(), None)
            ]
        );
    }
    #[test]
    fn timing() {
        let text = transform("ab/cd", Karaoke, true, 1000);
        assert_eq!(text, r"{\k50}ab{\k50}cd");
        assert_eq!(transform(&text, Clear, true, 0), "abcd");
        assert_eq!(transform(r"{\i1\kf20}ą", Clear, true, 0), r"{\i1}ą");
        let mut rows = vec![
            Cue(0, 1040, "  A  b ! ".into(), None),
            Cue(1000, 2000, "x".into(), None),
        ];
        apply(&mut rows, &[0].into(), Fix, false);
        assert_eq!(rows[0], Cue(0, 1000, "A b!".into(), None));
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum WorkMode {
    #[default]
    Normal,
    Timing,
    Edit,
}
impl WorkMode {
    pub fn next(self) -> Self {
        match self {
            Self::Normal => Self::Timing,
            Self::Timing => Self::Edit,
            Self::Edit => Self::Normal,
        }
    }
    pub fn locked(self) -> bool {
        self == Self::Edit
    }
    pub fn timing(self) -> bool {
        self == Self::Timing
    }
    pub fn allows(self, op: Edit) -> bool {
        use Edit::*;
        match self {
            Self::Normal => true,
            Self::Timing => matches!(op, Delay | Delete),
            Self::Edit => !matches!(
                op,
                Delete | Delay | Merge | MergeSentences | Dialog | Split | SplitAll
            ),
        }
    }
    pub fn permits_history(self, rows: &[Cue], next: &[Cue]) -> bool {
        !self.locked()
            || (rows.len() == next.len()
                && rows.iter().zip(next).all(|(a, b)| (a.0, a.1) == (b.0, b.1)))
    }
}
#[test]
fn edit_lock() {
    let normal = WorkMode::default();
    let timing = normal.next();
    let edit = timing.next();
    assert!(timing.timing() && edit.locked() && edit.next() == normal);
    for op in [
        Edit::Delete,
        Edit::Delay,
        Edit::Merge,
        Edit::Dialog,
        Edit::MergeSentences,
        Edit::Split,
        Edit::SplitAll,
    ] {
        assert!(!edit.allows(op));
    }
    assert!(edit.allows(Edit::JoinLines) && edit.allows(Edit::Style('i')));
    let a = [Cue(10, 100, "A".into(), None)];
    let mut b = a.clone();
    b[0].2 = "B".into();
    assert!(edit.permits_history(&a, &b));
    b[0].1 += 1;
    assert!(!edit.permits_history(&a, &b));
    assert!(!edit.permits_history(&a, &[]));
    assert!(normal.permits_history(&a, &b));
}

#[test]
fn filtered_ranges_skip_hidden_rows() {
    let mut selection = Selection::default();
    let visible = Some(&[1, 3, 7, 10][..]);
    selection.visible_range(7, 1, visible);
    assert_eq!(selection.targets(7), BTreeSet::from([1, 3, 7]));
    selection.visible_range(0, 12, visible);
    assert_eq!(selection.targets(7), BTreeSet::from([1, 3, 7, 10]));
    selection.visible_range(1, 3, None);
    assert_eq!(selection.targets(1), BTreeSet::from([1, 2, 3]));
}

// Return an insertion point or the existing row without changing any neighbours.
pub fn timing_slot(
    rows: &[Cue],
    edit: Option<usize>,
    start: u64,
    end: u64,
    gap: u64,
) -> Option<usize> {
    if start >= end {
        return None;
    }
    let i = edit.unwrap_or_else(|| rows.partition_point(|r| r.0 < start));
    let right = i.checked_add(usize::from(edit.is_some()))?;
    if right > rows.len()
        || rows[..i].iter().any(|r| r.1.saturating_add(gap) > start)
        || rows
            .get(right)
            .is_some_and(|r| end.saturating_add(gap) > r.0)
    {
        return None;
    }
    Some(i)
}

#[test]
fn space_timing_protects_neighbours() {
    let rows = [
        Cue(100, 500, String::new(), None),
        Cue(1500, 2000, String::new(), None),
    ];
    assert_eq!(timing_slot(&rows, None, 550, 1450, 50), Some(1));
    assert_eq!(timing_slot(&rows, None, 549, 1450, 50), None);
    assert_eq!(timing_slot(&rows, None, 550, 1451, 50), None);
    assert_eq!(timing_slot(&rows, Some(0), 200, 1400, 50), Some(0));
    assert_eq!(timing_slot(&rows, Some(1), 450, 1700, 0), None);
    assert_eq!(timing_slot(&[], Some(0), 0, 1000, 0), None);
    assert_eq!(timing_slot(&[], None, 0, 1000, 0), Some(0));
}
