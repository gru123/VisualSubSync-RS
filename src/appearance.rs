use gpui_kit::{prelude::*, *};

pub const PALETTE: [u32; 9] = [
    0x9999ff, 0x99ccff, 0x99ffff, 0x99ffcc, 0x99ff99, 0xccff99, 0xffff99, 0xffcc99, 0xff9999,
];

use super::metrics;
pub fn speed(v: f64) -> u32 {
    let i = [
        v < 4.,
        v < 7.,
        v < 10.,
        v < 13.,
        v <= 16.,
        v <= 19.,
        v <= 22.,
        v <= 25.,
    ]
    .into_iter()
    .position(|x| x)
    .unwrap_or(8);
    PALETTE[i]
}
pub fn duration(v: u64) -> u32 {
    let i = [
        v < 500,
        v < 750,
        v < 1000,
        v < 2000,
        v <= 3000,
        v <= 4000,
        v <= 5000,
        v <= 6000,
    ]
    .into_iter()
    .position(|x| x)
    .unwrap_or(8);
    PALETTE[8 - i]
}
pub fn score(text: String, width: f32, color: u32) -> Div {
    super::cell(text, width)
        .bg(rgb(color))
        .text_color(rgb(0x10141b))
        .text_center()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
}
fn ranges(text: &str, light: bool) -> Vec<(std::ops::Range<usize>, u32)> {
    let mut runs = Vec::new();
    let mut stack = Vec::new();
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => stack.push((c, i)),
            ')' | ']' | '}' => {
                if let Some(&(open, start)) = stack.last() {
                    if matches!((open, c), ('(', ')') | ('[', ']') | ('{', '}')) {
                        stack.pop();
                        runs.push((
                            start,
                            i + 1,
                            match (open, light) {
                                ('[', false) => 0xffda66,
                                ('[', true) => 0x855300,
                                ('{', false) => 0xff83c8,
                                ('{', true) => 0xb00060,
                                (_, false) => 0xd3adff,
                                (_, true) => 0x5935a0,
                            },
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    let mut edges: Vec<_> = runs.iter().flat_map(|&(a, b, _)| [a, b]).collect();
    edges.sort_unstable();
    edges.dedup();
    edges
        .windows(2)
        .filter_map(|pair| {
            let &(_, _, color) = runs
                .iter()
                .find(|&&(a, b, _)| a <= pair[0] && pair[1] <= b)?;
            Some((pair[0]..pair[1], color))
        })
        .collect()
}
pub fn highlights(text: &str, light: bool) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    ranges(text, light)
        .into_iter()
        .map(|(range, color)| {
            (
                range,
                HighlightStyle {
                    color: Some(rgb(color).into()),
                    ..Default::default()
                },
            )
        })
        .collect()
}
pub fn caption(raw: &str, light: bool) -> StyledText {
    let text = raw.replace('\n', "  /  ");
    let styles = highlights(&text, light);
    StyledText::new(text).with_highlights(styles)
}
#[cfg(test)]
mod tests {
    #[test]
    fn nested_colors() {
        let text = r"Ż [a (b {\an8})]";
        for light in [true, false] {
            let runs = super::ranges(text, light);
            assert_eq!(runs.len(), 5);
            assert_eq!(&text[runs[2].0.clone()], r"{\an8}");
            assert_ne!(runs[0].1, runs[1].1);
            assert_ne!(runs[2].1, runs[1].1);
            assert_ne!(runs[2].1, runs[0].1);
        }
    }

    #[test]
    fn ratings() {
        assert_eq!(super::wpm("- <b>Dzień</b> dobry! [tekst]", 1000, 7), 120.);
        assert_eq!(super::wpm("", 2000, 7), 0.);
        assert_eq!(super::metrics::count(r"{\i1}<i>Żółć</i>", 7), 4);
        let rows = [
            crate::Cue(0, 1000, "a".into(), None),
            crate::Cue(500, 1500, "aa".into(), None),
        ];
        assert!(super::metrics::cps(&rows, 1, 7, None) > 2.);
        assert_eq!(super::speed(13.), super::duration(2000));
        assert_eq!(super::speed(16.), super::duration(3000));
        assert_eq!(super::speed(25.1), super::duration(499));
        assert_eq!(super::speed(3.9), super::duration(6001));
    }
}

pub fn wpm(text: &str, duration: u64, mask: u8) -> f64 {
    let clean = metrics::clean(text, mask);
    let words = clean
        .split_whitespace()
        .filter(|s| s.chars().any(char::is_alphanumeric))
        .count();
    words as f64 * 60000. / duration.max(1) as f64
}
