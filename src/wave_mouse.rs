// Keep the time under the pointer fixed unless we hit a media boundary.
pub fn zoom(start: u64, span: u64, total: u64, fraction: f64, inward: bool) -> (u64, u64) {
    let next = if inward {
        (span * 4 + 2) / 5
    } else {
        (span * 5 + 2) / 4
    }
    .clamp(500, total.max(500));
    let anchor = |width: u64| (fraction.clamp(0., 1.) * width as f64).round() as u64;
    (
        (start + anchor(span))
            .saturating_sub(anchor(next))
            .min(total.saturating_sub(next)),
        next,
    )
}

pub fn pan(start: u64, span: u64, total: u64, pages: f64) -> u64 {
    start
        .saturating_add_signed((pages * span as f64).round() as i64)
        .min(total.saturating_sub(span))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointer_zoom() {
        assert_eq!(zoom(3000, 12000, 60000, 0.75, true), (4800, 9600));
        assert_eq!(zoom(4800, 9600, 60000, 0.75, false), (3000, 12000));
        assert_eq!(zoom(9000, 1000, 10000, 0., false), (8750, 1250));
        assert_eq!(zoom(0, 500, 200, 0.5, true), (0, 500));
    }
    #[test]
    fn scrolling() {
        assert_eq!(pan(0, 12000, 60000, 0.25), 3000);
        assert_eq!(pan(100, 12000, 60000, -0.25), 0);
        assert_eq!(pan(47000, 12000, 60000, 0.5), 48000);
    }
}

// VSS keeps 1/8 of the page behind the playback cursor when paging.
pub fn follow(start: u64, span: u64, total: u64, head: u64) -> Option<u64> {
    if span == 0 || (start..start.saturating_add(span)).contains(&head) {
        return None;
    }
    let next = head
        .saturating_sub(span / 8)
        .min(total.saturating_sub(span));
    (next != start).then_some(next)
}

pub fn play_range(
    cue: (u64, u64),
    cursor: Option<u64>,
    selection: Option<(u64, u64)>,
    total: u64,
    end: bool,
    repeat: bool,
) -> (u64, u64) {
    let (a, b) = match (selection, cursor, repeat) {
        (Some(range), _, _) => range,
        (None, Some(start), false) => (start.min(total.saturating_sub(1)), total),
        _ => cue,
    };
    (a, if end { total.max(b) } else { b })
}

// Choose the closest word boundary, excluding formatting tags from the count.
pub fn word_boundary(text: &str, elapsed: u64, duration: u64) -> usize {
    let mut positions = Vec::new();
    let mut count = 0u64;
    let mut offset = 0;
    crate::list_edit::tokens(text, |part, tag| {
        if !tag {
            for (i, c) in part.char_indices() {
                if c.is_whitespace() || c == '/' {
                    positions.push((offset + i, count));
                }
                count += 1;
            }
        }
        offset += part.len();
    });
    positions
        .into_iter()
        .filter(|(i, n)| *n > 0 && !text[*i..].trim().is_empty())
        .min_by_key(|(_, n)| (n * duration).abs_diff(count * elapsed))
        .map_or(text.len(), |(i, _)| i)
}

// Split the current karaoke interval, preserving previously timed syllables.
pub fn marker(text: &str, elapsed: u64, duration: u64) -> Option<String> {
    let mut start = 0;
    let mut rest = text;
    let mut prefix = String::new();
    let mut end = duration / 10;
    let mut suffix = "";
    while let Some(s) = rest.strip_prefix(r"{\k") {
        let (num, body) = s.split_once('}')?;
        let next = start + num.parse::<u32>().ok()? as u64;
        let pos = body.find(r"{\k").unwrap_or(body.len());
        if elapsed / 10 < next {
            end = next;
            rest = &body[..pos];
            suffix = &body[pos..];
            break;
        }
        prefix.push_str(&rest[..rest.len() - body.len() + pos]);
        start = next;
        rest = &body[pos..];
    }
    let at = elapsed / 10;
    if at <= start || at >= end || rest.contains(r"{\k") {
        return None;
    }
    let i = word_boundary(rest, at - start, end - start);
    if i == rest.len() {
        return None;
    }
    let (a, b) = rest.split_at(i);
    let b = b.strip_prefix('/').unwrap_or(b);
    Some(format!(
        r"{prefix}{{\k{}}}{a}{{\k{}}}{b}{suffix}",
        at - start,
        end - at
    ))
}

#[cfg(test)]
mod wave_tests {
    use super::*;
    #[test]
    fn paging() {
        assert_eq!(follow(0, 12000, 50000, 11999), None);
        assert_eq!(follow(0, 12000, 50000, 12000), Some(10500));
        assert_eq!(follow(10500, 12000, 50000, 300), Some(0));
        assert_eq!(follow(0, 12000, 50000, 49800), Some(38000));
        assert_eq!(follow(0, 12000, 5000, 4999), None);
    }
    #[test]
    fn ranges() {
        let c = (100, 500);
        assert_eq!(play_range(c, None, None, 900, false, false), c);
        assert_eq!(play_range(c, Some(50), None, 900, false, false), (50, 900));
        assert_eq!(play_range(c, Some(300), Some(c), 900, false, false), c);
        assert_eq!(
            play_range(c, Some(300), None, 900, false, false),
            (300, 900)
        );
        assert_eq!(play_range(c, Some(300), None, 900, false, true), c);
        assert_eq!(
            play_range(c, Some(750), None, 900, false, false),
            (750, 900)
        );
        for looping in [false, true] {
            assert_eq!(
                play_range(c, None, Some((50, 200)), 900, false, looping),
                (50, 200)
            );
        }
        assert_eq!(
            play_range(c, None, Some((50, 200)), 900, true, false),
            (50, 900)
        );
    }
    #[test]
    fn markers() {
        let text = marker("a/b/c", 300, 900).unwrap();
        assert_eq!(marker(&text, 600, 900).unwrap(), r"{\k30}a{\k30}b{\k30}c");
        assert_eq!(word_boundary("{\\an8}Żółć test", 1, 2), "{\\an8}Żółć".len());
    }
}

// Keep the full time span of both markers. When the gap covers a violet
// zone, reserve the middle third of the waveform for the brown overlay.
pub fn gap_band(zones: &[(u64, u64)], a: u64, b: u64, height: f32, netflix: bool) -> (f32, f32) {
    // Zone ends are sorted because every cut uses the same offsets.
    let first = zones.partition_point(|&(_, end)| end <= a);
    if !netflix && zones.get(first).is_some_and(|&(start, _)| start < b) {
        (height / 3., height / 3.)
    } else {
        (0., height)
    }
}

// The cut stays visible even when the subtitle covers its whole safety zone.
pub fn safety_zones(
    cuts: &[u64],
    frames: impl Iterator<Item = (u64, u64)>,
    [before, after, filter]: [u64; 3],
    base: u64,
    length: u64,
) -> Vec<(u64, u64)> {
    if before + after == 0 {
        return Vec::new();
    }
    let mut hidden = vec![false; cuts.len()];
    if filter > 0 {
        for (a, b) in frames {
            if b.saturating_sub(a) <= 2 * filter {
                continue;
            }
            let i = cuts.partition_point(|&t| t <= a + filter);
            let j = cuts.partition_point(|&t| t < b - filter);
            hidden[i..j].fill(true);
        }
    }
    cuts.iter()
        .zip(hidden)
        .filter_map(|(&t, hide)| {
            let l = t.saturating_sub(before).max(base);
            let r = (t + after).min(base + length);
            (!hide && l < r).then_some((l, r))
        })
        .collect()
}

#[cfg(test)]
mod safety_tests {
    use super::{gap_band, safety_zones};

    #[test]
    fn spirit_gap_keeps_violet_visible() {
        let zones = safety_zones(&[2000], [(1000, 1920)].into_iter(), [83, 0, 501], 0, 4000);
        assert_eq!(zones, [(1917, 2000)]);
        assert_eq!(gap_band(&zones, 1920, 2000, 300., false), (100., 100.));
        assert_eq!(gap_band(&zones, 1900, 2000, 300., false), (100., 100.));
        assert_eq!(gap_band(&zones, 2000, 2080, 300., false), (0., 300.));
        assert_eq!(gap_band(&zones, 1920, 2000, 300., true), (0., 300.));
        let hidden = safety_zones(&[2000], [(1000, 3000)].into_iter(), [83, 0, 501], 0, 4000);
        assert!(hidden.is_empty());
        assert_eq!(gap_band(&hidden, 1920, 2000, 300., false), (0., 300.));
    }

    #[test]
    fn boundaries() {
        let cuts = [1250, 1251, 1749, 1750];
        let zones = |filter| {
            safety_zones(
                &cuts,
                [(1000, 2000)].into_iter(),
                [130, 130, filter],
                0,
                3000,
            )
        };
        assert_eq!(zones(250), [(1120, 1380), (1620, 1880)]);
        assert_eq!(zones(0).len(), 4);
    }
    #[test]
    fn clipped_asymmetric() {
        let cuts = [980, 2050];
        assert_eq!(
            safety_zones(&cuts, std::iter::empty(), [100, 40, 0], 1000, 1000),
            [(1000, 1020), (1950, 2000)]
        );
        assert!(safety_zones(&cuts, std::iter::empty(), [0; 3], 1000, 1000).is_empty());
    }
}

pub fn convert_offset(value: u64, to_frames: bool, (num, den): (u64, u64)) -> u64 {
    let (n, d) = (num as u128, den as u128 * 1000);
    let (mul, div) = if to_frames { (n, d) } else { (d, n) };
    ((value as u128 * mul + div / 2) / div).min(60000) as u64
}

pub fn offsets_ms(ms: [u64; 3], frames: [Option<u64>; 3], rate: Option<(u64, u64)>) -> [u64; 3] {
    [0, 1, 2].map(|i| match (frames[i], rate) {
        (Some(n), Some(fps)) => convert_offset(n, false, fps),
        _ => ms[i],
    })
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    #[test]
    fn mixed_units() {
        let ms = [130, 130, 250];
        let f = [Some(3), None, Some(6)];
        assert_eq!(offsets_ms(ms, f, None), ms);
        assert_eq!(offsets_ms(ms, f, Some((25, 1))), [120, 130, 240]);
        assert_eq!(offsets_ms(ms, f, Some((24000, 1001))), [125, 130, 250]);
        assert_eq!(convert_offset(1001, true, (30000, 1001)), 30);
    }
}

pub fn nearest_cut(t: u64, radius: u64, cuts: &[u64]) -> u64 {
    cuts.iter()
        .copied()
        .filter(|c| c.abs_diff(t) <= radius)
        .min_by_key(|c| c.abs_diff(t))
        .unwrap_or(t)
}

#[test]
fn snap_to_visible_cut() {
    assert_eq!(nearest_cut(1000, 60, &[940, 1020]), 1020);
    assert_eq!(nearest_cut(1000, 60, &[940]), 940);
    assert_eq!(nearest_cut(1000, 60, &[939]), 1000);
    assert_eq!(nearest_cut(10, 60, &[]), 10);
}

// Non-Netflix presets use their own asymmetric shot offsets and minimum gap.
pub fn preset_edge(
    cuts: &[u64],
    t: u64,
    end: bool,
    radius: u64,
    [before, after, _]: [u64; 3],
    gap: u64,
    bounds: (u64, u64),
) -> Option<u64> {
    let (lo, hi) = bounds;
    let left = cuts.partition_point(|&c| c < t.saturating_sub(after + radius));
    let right = cuts.partition_point(|&c| c <= t.saturating_add(before.max(gap) + radius));
    let anchor = |c: u64| if end { c.saturating_sub(gap) } else { c };
    let inside = |v: u64| {
        let i = cuts.partition_point(|&c| c < v);
        cuts[i.saturating_sub(1)..(i + 1).min(cuts.len())]
            .iter()
            .any(|&c| {
                v != anchor(c)
                    && ((v < c && c - v < before)
                        || (v > c && v - c < after)
                        || (v == c && before + after > 0))
            })
    };
    let protected = inside(t);
    cuts[left..right]
        .iter()
        .flat_map(|&c| {
            [
                Some(anchor(c)),
                (before > 0).then(|| c.saturating_sub(before)),
                (after > 0).then(|| c.saturating_add(after)),
            ]
        })
        .flatten()
        .filter(|&v| (lo..=hi).contains(&v) && (protected || v.abs_diff(t) <= radius) && !inside(v))
        .min_by_key(|&v| v.abs_diff(t))
}

#[test]
fn preset_shot_edges() {
    let snap = |t, end| preset_edge(&[2000], t, end, 10, [160, 240, 0], 80, (0, 5000));
    assert_eq!(snap(1960, false), Some(2000));
    assert_eq!(snap(1960, true), Some(1920));
    assert_eq!(snap(1850, true), Some(1840));
    assert_eq!(snap(2180, false), Some(2240));
    assert_eq!(snap(2400, false), None);
    assert_eq!(
        preset_edge(&[2000], 1960, true, 10, [160, 240, 0], 80, (1930, 1990)),
        None
    );
    assert_eq!(
        preset_edge(&[], 2000, true, 10, [160, 240, 0], 80, (0, 5000)),
        None
    );
}
