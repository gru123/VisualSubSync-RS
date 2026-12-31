//! Project-local original-track checkpoints and exact translation matches.
use crate::{Cue, wave_track::Track};
use std::collections::BTreeMap;

// Absolute source timecode keeps checkpoints in place across program TC changes.
pub(super) type Points = BTreeMap<u64, i64>;

pub(super) fn append(data: &mut String, tracks: &[Points; 2]) {
    for (i, points) in tracks.iter().enumerate() {
        if points.is_empty() {
            continue;
        }
        data.push_str(&format!("\r\n[SyncPoints{}]\r\n", i + 1));
        for (t, offset) in points {
            data.push_str(&format!("{t}={offset}\r\n"));
        }
    }
}

pub(super) fn read(data: &str, slot: usize) -> Points {
    let section = format!("[SyncPoints{}]", slot + 1);
    data.lines()
        .skip_while(|line| line.trim() != section)
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .filter_map(|line| {
            let (time, value) = line.split_once('=')?;
            let t = time.parse::<u64>().ok()?;
            let offset = value.parse::<i64>().ok()?;
            (t < 36_000_000_000 && offset.unsigned_abs() < 36_000_000_000).then_some((t, offset))
        })
        .collect()
}

// Originals are sorted by start. If any earlier cue still overlaps, the match
// is ambiguous, including when a long cue spans several shorter ones.
fn unique(source: &[Cue], ends: &[u64], row: &Cue, tc: u64) -> Option<usize> {
    let start = row.0.checked_add(tc)?;
    let end = row.1.checked_add(tc)?;
    let i = source.partition_point(|c| c.0 < end).checked_sub(1)?;
    (source[i].1 > start && (i == 0 || ends[i - 1] <= start)).then_some(i)
}

pub(super) fn pairs<'a>(
    source: &'a [Cue],
    rows: &'a [Cue],
    tc: u64,
    track: Track,
) -> Vec<(usize, &'a str, &'a str)> {
    let mut ends = Vec::with_capacity(source.len());
    let mut end = 0;
    for cue in source {
        end = end.max(cue.1);
        ends.push(end);
    }
    // Check both directions. A translation spanning several originals also
    // disqualifies each of them as a source of a one-to-one translation.
    let (mut starts, mut stops): (Vec<_>, Vec<_>) = track
        .rows(rows)
        .map(|(_, r)| (r.0.saturating_add(tc), r.1.saturating_add(tc)))
        .unzip();
    starts.sort_unstable();
    stops.sort_unstable();
    let single = |cue: &Cue| {
        starts.partition_point(|&t| t < cue.1) == 1 + stops.partition_point(|&t| t <= cue.0)
    };
    track
        .rows(rows)
        .filter_map(|(j, row)| {
            let cue = &source[unique(source, &ends, row, tc)?];
            (single(cue) && !cue.2.trim().is_empty()).then_some((j, cue.2.as_str(), row.2.as_str()))
        })
        .collect()
}

#[cfg(test)]
fn suggestions(
    source: &[Cue],
    rows: &[Cue],
    active: usize,
    tc: u64,
    track: Track,
) -> Vec<(String, usize)> {
    crate::translation_memory::lookup(source, rows, active, tc, track, &[], 0)
        .into_iter()
        .filter(|m| m.score == 100)
        .map(|m| (m.text, m.count))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cue(t: u64, text: &str) -> Cue {
        Cue(t, t + 100, text.into(), None)
    }
    #[test]
    fn separate_points_and_invalid_input() {
        let mut data = String::new();
        let points = [
            Points::from([(100, 0), (300, -50)]),
            Points::from([(100, 77)]),
        ];
        append(&mut data, &points);
        data.push_str("bad\n5=-9223372036854775808\n[Other]\n1=1");
        assert_eq!(read(&data, 0), points[0]);
        assert_eq!(read(&data, 1), points[1]);
        assert!(read("", 0).is_empty());
    }
    #[test]
    fn exact_repeats_follow_tc_and_delivery() {
        let src = [
            cue(1000, "Hi there"),
            cue(1100, "Hi\nthere"),
            cue(1200, "Hi there"),
            cue(1300, "Hi there"),
            cue(1400, "Hi there!"),
        ];
        let mut rows = [
            cue(0, ""),
            cue(100, "Hej"),
            cue(200, "Cześć"),
            cue(300, "Hej"),
            cue(400, "Other"),
        ];
        rows[2].ensure_actor().delivery = crate::srt::Delivery::ForcedOnly;
        assert_eq!(
            suggestions(&src, &rows, 0, 1000, Track(None)),
            [("Hej".into(), 2), ("Cześć".into(), 1)]
        );
        assert_eq!(
            suggestions(&src, &rows, 0, 1000, Track(Some(false))),
            [("Hej".into(), 2)]
        );
        assert!(suggestions(&src, &rows, 0, 0, Track(None)).is_empty());
    }
    #[test]
    fn overlapping_or_split_sources_are_not_suggested() {
        let mut source = [cue(0, "Yes"), cue(100, "Yes"), cue(200, "Yes")];
        let rows = [cue(0, ""), cue(100, "A"), cue(100, "B"), cue(200, "")];
        assert!(suggestions(&source, &rows, 0, 0, Track(None)).is_empty());
        let split = [cue(0, ""), cue(0, "Part"), cue(100, "B")];
        assert!(suggestions(&source, &split, 0, 0, Track(None)).is_empty());
        source[0].1 = 300;
        assert!(suggestions(&source, &rows, 2, 0, Track(None)).is_empty());
    }
}
