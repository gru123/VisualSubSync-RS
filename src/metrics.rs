// Column rules from general_plugin.js and Common.READING_SPEED_DEF.
use super::Cue;

pub struct Lines {
    pub longest: usize,
    pub balance: f64,
    pub pixels: Option<usize>,
    pub top: bool,
    length: usize,
}

pub const ALL: u8 = 7;

// Only paired delimiters hide text. Keep original byte offsets for GPUI.
pub fn ignored(text: &str, mask: u8) -> Vec<std::ops::Range<usize>> {
    let mut stack = Vec::new();
    let mut spans: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, c) in text.char_indices() {
        let close = match c {
            '[' if mask & 1 != 0 => ']',
            '(' if mask & 2 != 0 => ')',
            '{' if mask & 4 != 0 || text[i..].starts_with("{\\") => '}',
            '<' => '>',
            _ => {
                if let Some(&(start, end)) = stack.last() {
                    if c == end {
                        stack.pop();
                        while spans.last().is_some_and(|r| r.start >= start) {
                            spans.pop();
                        }
                        spans.push(start..i + 1);
                    }
                }
                continue;
            }
        };
        stack.push((i, close));
    }
    spans
}
pub fn clean(text: &str, mask: u8) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    for span in ignored(text, mask) {
        out.push_str(&text[pos..span.start]);
        pos = span.end;
        if matches!(text.as_bytes()[span.start], b'[' | b'(' | b'{')
            && !text[span.start..].starts_with("{\\")
        {
            let rest = &text[pos..];
            let breaks = text[span].matches('\n').count();
            if out.ends_with(' ')
                && (breaks > 0
                    || rest.is_empty()
                    || rest.starts_with([' ', ',', '.', '!', '?', ':', ';', '\r', '\n']))
            {
                out.pop();
            }
            out.extend(std::iter::repeat_n('\n', breaks));
            if (out.is_empty() || out.ends_with('\n')) && rest.starts_with(' ') {
                pos += 1;
            }
        }
    }
    out.push_str(&text[pos..]);
    out
}
pub fn count(text: &str, mask: u8) -> usize {
    clean(text, mask)
        .encode_utf16()
        .filter(|&n| n != 10 && n != 13)
        .count()
}
pub fn line_counts(text: &str, mask: u8) -> impl Iterator<Item = usize> {
    let mut rows = vec![0usize];
    for c in clean(text, mask).chars() {
        match c {
            '\n' => rows.push(0),
            '\r' => {}
            _ => *rows.last_mut().unwrap() += c.len_utf16(),
        }
    }
    rows.into_iter()
}
pub fn lines(text: &str, measure: impl FnMut(&str) -> Option<usize>) -> Lines {
    measure_lines(text, ALL, measure)
}
pub fn measure_lines(
    text: &str,
    mask: u8,
    mut measure: impl FnMut(&str) -> Option<usize>,
) -> Lines {
    let mut top = false;
    super::list_edit::tokens(text, |tag, is_tag| {
        if is_tag
            && tag.starts_with('{')
            && tag
                .trim_end_matches('}')
                .split('\\')
                .skip(1)
                .any(|s| s.trim() == "an8")
        {
            top = true;
        }
    });
    let clean = clean(text, mask);
    let mut longest = 0;
    let mut shortest = usize::MAX;
    let mut pixels = Some(0);
    for line in clean.split('\n') {
        let line = line.trim_end_matches('\r');
        let n = line.encode_utf16().count();
        longest = longest.max(n);
        shortest = shortest.min(n);
        pixels = pixels.and_then(|width| measure(line).map(|p| width.max(p)));
    }
    let balance = if shortest == 0 {
        1.
    } else {
        shortest as f64 / longest as f64
    };
    Lines {
        longest,
        balance,
        pixels,
        top,
        length: vss_length(&clean),
    }
}

// VSS exposes Windows line endings to JS, whose string length counts UTF-16 units.
fn vss_length(clean: &str) -> usize {
    clean.encode_utf16().count() + clean.matches('\n').count() - clean.matches("\r\n").count()
}

// A delivery changes the reading sequence. A text search only hides rows.
pub fn previous(rows: &[Cue], i: usize, delivery: Option<bool>) -> Option<usize> {
    rows[..i]
        .iter()
        .rposition(|r| delivery.is_none_or(|f| r.delivery().includes(f)))
}

pub fn next_start(rows: &[Cue], i: usize, delivery: Option<bool>) -> Option<u64> {
    rows[i + 1..]
        .iter()
        .find(|r| delivery.is_none_or(|f| r.delivery().includes(f)))
        .map(|r| r.0)
}

fn reading_start(
    rows: &[Cue],
    i: usize,
    delivery: Option<bool>,
    length: impl Fn(&str) -> usize,
) -> u64 {
    let mut first = i;
    while let Some(prev) = previous(rows, first, delivery) {
        if rows[prev].1 <= rows[first].0 {
            break;
        }
        first = prev;
    }
    let mut prior = &rows[first];
    let mut start = prior.0;
    for cue in rows[first..=i]
        .iter()
        .skip(1)
        .filter(|r| delivery.is_none_or(|f| r.delivery().includes(f)))
    {
        let duration = (length(&prior.2) as f64 * 1000. / 34.95).ceil() as u64 + 500;
        start = (start + duration).min(prior.1).clamp(cue.0, cue.1);
        prior = cue;
    }
    start
}

pub fn cps(rows: &[Cue], i: usize, mask: u8, delivery: Option<bool>) -> f64 {
    let len = count(&rows[i].2, mask);
    if len == 0 {
        return 0.;
    }
    let start = reading_start(rows, i, delivery, |s| count(s, mask));
    len as f64 * 1000. / (rows[i].1 - start) as f64
}

pub fn rating(
    rows: &[Cue],
    i: usize,
    lines: &Lines,
    mask: u8,
    delivery: Option<bool>,
) -> (&'static str, usize, f64) {
    let start = reading_start(rows, i, delivery, |s| vss_length(&clean(s, mask)));
    let duration = rows[i].1 - start;
    let speed = if duration <= 500 {
        f64::INFINITY
    } else {
        lines.length as f64 * 1000. / (duration - 500) as f64
    };
    let index = [5., 10., 13., 15., 23., 27., 31., 35.].partition_point(|&limit| speed >= limit);
    (
        [
            "too_slow",
            "slow_acceptable",
            "a_bit_slow",
            "good",
            "perfect",
            "good",
            "a_bit_fast",
            "fast_acceptable",
            "too_fast",
        ][index],
        index,
        speed,
    )
}
pub fn frames(ms: i64, (num, den): (u64, u64)) -> i64 {
    let unit = 1000 * den as i128;
    let count = (ms.unsigned_abs() as i128 * num as i128 + unit / 2) / unit;
    ms.signum() * count as i64
}

#[cfg(test)]
mod tests {
    #[test]
    fn annotations() {
        assert_eq!(super::clean("A [x\ny] B", 7), "A\nB");
        let s = r"{\an8}Jedziemy [wymowa] do miasta (uwaga) [opis].";
        assert_eq!(super::clean(s, 7), "Jedziemy do miasta.");
        assert_eq!(super::clean("[imię] Jan {opis} (x)", 1), "Jan {opis} (x)");
        assert_eq!(super::clean("A [x (y)] B\n[tekst", 7), "A B\n[tekst");
        assert_eq!(super::clean(r"{\i1}A [x] (y) {z}", 0), "A [x] (y) {z}");
    }
    #[test]
    fn editor_counts() {
        let text = "{\\an8}<i>Żółć!</i>\r\n\nA B\n";
        assert_eq!(
            super::line_counts(text, 7).collect::<Vec<_>>(),
            [5, 0, 3, 0]
        );
        assert_eq!(super::line_counts("😀", 7).next(), Some(2));
    }
    #[test]
    fn separate_maxima() {
        let stats = super::lines(
            r"{\i1\an8}<b>iiii</b>
WW",
            |line| Some(if line == "WW" { 40 } else { 20 }),
        );
        assert_eq!(
            (stats.longest, stats.pixels, stats.balance, stats.top),
            (4, Some(40), 0.5, true)
        );
        assert_eq!(stats.length, 8);
        let single = super::lines("🎬", |_| None);
        assert_eq!((single.longest, single.balance, single.top), (2, 1., false));
    }
    #[test]
    fn numeric_reading_speed() {
        let mut rows = [super::Cue(0, 1500, "12345".into(), None)];
        let stats = super::lines(&rows[0].2, |_| None);
        assert_eq!(super::rating(&rows, 0, &stats, 7, None).2, 5.);
        rows[0].1 = 500;
        assert!(super::rating(&rows, 0, &stats, 7, None).2.is_infinite());
    }
    #[test]
    fn sample_rating() {
        let rows = [super::Cue(
            3000,
            5110,
            r"{\an8}Välkommen till Svenskåren, Nidramaxelon.".into(),
            None,
        )];
        let stats = super::lines(&rows[0].2, |_| None);
        assert_eq!(super::rating(&rows, 0, &stats, 7, None).1, 5);
    }
    #[test]
    fn signed_frames() {
        assert_eq!(super::frames(650, (24000, 1001)), 16);
        assert_eq!(super::frames(-60, (25, 1)), -2);
        assert_eq!(super::frames(0, (25, 1)), 0);
    }
}

#[test]
fn delivery_matches_separate_exports() {
    use crate::srt::Delivery::*;
    let rows = [
        (0, 1600, Both),
        (100, 1100, ForcedOnly),
        (300, 1800, Regular),
        (1200, 2800, ForcedOnly),
        (1500, 3000, Both),
        (2500, 4400, Regular),
    ]
    .map(|(a, b, d)| {
        let mut cue = Cue(a, b, "Reading time".into(), None);
        cue.ensure_actor().delivery = d;
        cue
    });
    for forced in [true, false] {
        let view = Some(forced);
        let export: Vec<_> = rows
            .iter()
            .filter(|r| r.delivery().includes(forced))
            .cloned()
            .collect();
        for (j, (i, r)) in rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.delivery().includes(forced))
            .enumerate()
        {
            let stats = lines(&r.2, |_| None);
            assert_eq!(
                previous(&rows, i, view).map(|p| rows[p].1),
                j.checked_sub(1).map(|p| export[p].1)
            );
            assert_eq!(next_start(&rows, i, view), export.get(j + 1).map(|r| r.0));
            assert_eq!(cps(&rows, i, 7, view), cps(&export, j, 7, None));
            assert_eq!(
                rating(&rows, i, &stats, 7, view),
                rating(&export, j, &stats, 7, None)
            );
        }
    }
    assert_eq!(previous(&rows, 4, Some(true)), Some(3));
    assert_eq!(previous(&rows, 4, Some(false)), Some(2));
    assert_eq!(next_start(&rows, 4, Some(true)), None);
    assert_ne!(cps(&rows, 4, 7, Some(true)), cps(&rows, 4, 7, Some(false)));
}
