use super::Cue;

pub const MARKERS: &str = "-‐‑‒–—―−";

// Locate the dialogue marker after optional ASS or SRT formatting.
fn marker(line: &str, markers: &str) -> Option<(usize, usize)> {
    let mut tail = line.trim_start();
    loop {
        let close = match tail.chars().next()? {
            '{' => '}',
            '<' => '>',
            _ => break,
        };
        tail = tail.split_once(close)?.1.trim_start();
    }
    let ch = tail.chars().next()?;
    if !markers.contains(ch) {
        return None;
    }
    let body = tail[ch.len_utf8()..].trim_start();
    if body.is_empty() {
        return None;
    }
    Some((line.len() - tail.len(), line.len() - body.len()))
}

// Decide on original boundaries so a long chain is processed only once.
fn continues(left: &Cue, right: &Cue, markers: &str) -> bool {
    if right.0 < left.0 || right.3.as_ref().is_some_and(|e| e.scene) {
        return false;
    }
    if right.2.lines().any(|line| marker(line, markers).is_some())
        || left
            .2
            .lines()
            .skip(1)
            .any(|line| marker(line, markers).is_some())
    {
        return false;
    }
    let a = super::metrics::clean(&left.2, 5);
    let b = super::metrics::clean(&right.2, 5);
    let a = a.trim_end_matches(|c: char| c.is_whitespace() || "”’»\"".contains(c));
    let b = b.trim_start_matches(|c: char| c.is_whitespace() || "„“‘«\"".contains(c));
    if !a.chars().any(char::is_alphanumeric) || !b.chars().any(char::is_alphanumeric) {
        return false;
    }
    let tail = b.strip_prefix("...").or_else(|| b.strip_prefix('…'));
    a.ends_with([',', ';'])
        || tail
            .unwrap_or(b)
            .trim_start()
            .starts_with(char::is_lowercase)
        || (tail.is_some() && (a.ends_with("...") || a.ends_with('…')))
}

pub fn merge_sentences(
    rows: &mut Vec<Cue>,
    active: usize,
    markers: &str,
    track: crate::wave_track::Track,
) -> usize {
    let mut joins = vec![false; rows.len()];
    let mut prev: Option<&Cue> = None;
    for (i, row) in track.rows(rows) {
        joins[i] =
            prev.is_some_and(|p| p.delivery() == row.delivery() && continues(p, row, markers));
        prev = Some(row);
    }
    let mut out: Vec<Cue> = Vec::with_capacity(rows.len());
    let mut index = active;
    let mut group = 0;
    for (i, row) in rows.drain(..).enumerate() {
        if !track.shows(&row) {
            if i == active {
                index = out.len();
            }
            out.push(row);
            continue;
        }
        // Compare with the whole group: an unnamed fragment must not bridge two actors.
        let compatible = out.get(group).is_some_and(|prev| match (&prev.3, &row.3) {
            (Some(a), Some(b)) => {
                a.style == b.style
                    && (a.actor.is_empty() || b.actor.is_empty() || a.actor == b.actor)
            }
            _ => !prev.is_ass() && !row.is_ass(),
        });
        if compatible && joins[i] {
            let prev = &mut out[group];
            if prev.3.is_none() {
                prev.3 = row.3.clone();
            }
            if let (Some(a), Some(b)) = (&mut prev.3, &row.3) {
                if a.actor.is_empty() {
                    a.actor.clone_from(&b.actor);
                }
            }
            prev.1 = prev.1.max(row.1);
            prev.2.truncate(prev.2.trim_end().len());
            prev.2.push(' ');
            prev.2.push_str(row.2.trim_start());
        } else {
            group = out.len();
            out.push(row);
        }
        if i == active {
            index = group;
        }
    }
    *rows = out;
    index
}

#[cfg(test)]
mod sentence_tests {
    use super::*;
    fn cues(parts: &[&str]) -> Vec<Cue> {
        parts
            .iter()
            .enumerate()
            .map(|(i, s)| Cue(i as u64 * 1000, i as u64 * 1000 + 950, s.to_string(), None))
            .collect()
    }
    #[test]
    fn filtered_sentence_preserves_hidden_and_shared_rows() {
        let mut rows = cues(&["Hello,", "sign", "world", "again"]);
        rows[1].ensure_actor().delivery = crate::srt::Delivery::ForcedOnly;
        rows[3].ensure_actor().delivery = crate::srt::Delivery::Both;
        let original = rows.clone();
        assert_eq!(
            merge_sentences(&mut rows, 2, MARKERS, crate::wave_track::Track(Some(false))),
            0
        );
        assert_eq!(rows[0].2, "Hello, world");
        assert_eq!(rows[1..], [original[1].clone(), original[3].clone()]);
    }
    #[test]
    fn chain() {
        let mut rows = cues(&["Wiem,", "<i>Anno,</i>", r"{\i1}że to", "prawda.", "Koniec."]);
        assert_eq!(
            merge_sentences(&mut rows, 2, MARKERS, crate::wave_track::Track(None)),
            0
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            Cue(
                0,
                3950,
                r"Wiem, <i>Anno,</i> {\i1}że to prawda.".into(),
                None
            )
        );
    }
    #[test]
    fn boundaries() {
        let mut rows = cues(&[
            "Hej,",
            "– odpowiedź",
            "[szum]",
            "cisza",
            "",
            "dalej",
            "Tak…",
            "…Anna",
        ]);
        assert_eq!(
            merge_sentences(&mut rows, 7, MARKERS, crate::wave_track::Track(None)),
            6
        );
        assert_eq!(rows.len(), 7);
    }
    #[test]
    fn actors_and_scenes() {
        let mut rows = cues(&["Ja", "też", "mówię", "dalej"]);
        for (i, r) in rows.iter_mut().enumerate() {
            r.3 = Some(vss_dark::ass::Event {
                line: i,
                actor: ["A", "", "B", "B"][i].into(),
                style: "Default".into(),
                voice: None,
                delivery: Default::default(),
                scene: i == 3,
            });
        }
        assert_eq!(
            merge_sentences(&mut rows, 2, MARKERS, crate::wave_track::Track(None)),
            1
        );
        assert_eq!(rows.len(), 3);
    }
}

fn weight(text: &str) -> u64 {
    let mut n = 0;
    super::list_edit::tokens(text, |s, tag| {
        if !tag {
            n += s.chars().filter(|&c| c != '\n').count() as u64
        }
    });
    n
}

// Carry formatting that spans a speaker boundary into the new cue.
fn formatted(parts: &mut [String]) {
    let mut html: Vec<(String, String)> = Vec::new();
    let mut overrides = String::new();
    for part in parts {
        let mut text = overrides.clone();
        for (_, open) in &html {
            text.push_str(open)
        }
        text.push_str(part);
        super::list_edit::tokens(part, |s, tag| {
            if !tag {
                return;
            }
            if s.starts_with("{\\") {
                if !s.contains("\\k") && !s.contains("\\K") {
                    overrides.push_str(s)
                }
            } else if s.starts_with('<') {
                let name = s[1..s.len() - 1]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if let Some(close) = name.strip_prefix('/') {
                    if let Some(i) = html.iter().rposition(|(t, _)| t == close) {
                        html.remove(i);
                    }
                } else if matches!(name.as_str(), "i" | "b" | "u" | "s" | "font") {
                    html.push((name, s.into()))
                }
            }
        });
        for (name, _) in html.iter().rev() {
            text.push_str(&format!("</{name}>"))
        }
        *part = text;
    }
}

pub fn dialog(row: &Cue, markers: &str, fps: Option<(u64, u64)>) -> Option<Vec<Cue>> {
    let mut parts: Vec<String> = Vec::new();
    for line in row.2.split('\n') {
        if let Some((a, b)) = marker(line, markers) {
            parts.push(format!("{}{}", line[..a].trim_start(), &line[b..]));
        } else {
            let last = parts.last_mut()?;
            last.push('\n');
            last.push_str(line);
        }
    }
    if parts.len() < 2 {
        return None;
    }
    let lengths: Vec<_> = parts.iter().map(|s| weight(s)).collect();
    if lengths.contains(&0) {
        return None;
    }
    let total = lengths.iter().sum::<u64>();
    // Round cumulative boundaries to centiseconds for ASS or to video frames for SRT.
    let (num, den) = if row.is_ass() {
        (100, 1)
    } else {
        fps.unwrap_or((1000, 1))
    };
    let unit = 1000 * den as u128;
    let num = num as u128;
    let tick = |ms: u64| (ms as u128 * num + unit / 2) / unit;
    let (first, last) = (tick(row.0), tick(row.1));
    if last - first < parts.len() as u128 {
        return None;
    }
    formatted(&mut parts);
    let mut rows = Vec::new();
    let mut used = 0;
    let mut prev = first;
    let mut start = row.0;
    for (i, (text, n)) in parts.into_iter().zip(&lengths).enumerate() {
        used += *n;
        let left = (lengths.len() - 1 - i) as u128;
        let boundary = (first
            + ((last - first) * used as u128 + total as u128 / 2) / total as u128)
            .clamp(prev + 1, last - left);
        let end = if left == 0 {
            row.1
        } else {
            ((boundary * unit + num / 2) / num) as u64
        };
        if end <= start {
            return None;
        }
        let mut event = row.3.clone();
        if let Some(e) = &mut event {
            e.scene &= i == 0
        }
        rows.push(Cue(start, end, text, event));
        prev = boundary;
        start = end;
    }
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::{MARKERS, dialog};
    use crate::srt::Cue;
    #[test]
    fn proportional() {
        let row = Cue(100, 6100, "– A\n— BB\n− CCC".into(), None);
        let parts = dialog(&row, MARKERS, None).unwrap();
        assert_eq!(
            parts
                .iter()
                .map(|p| (p.0, p.1, p.2.as_str()))
                .collect::<Vec<_>>(),
            [(100, 1100, "A"), (1100, 3100, "BB"), (3100, 6100, "CCC")]
        );
        assert!(dialog(&row, "-", None).is_none());
    }
    #[test]
    fn tags_and_continuation() {
        let row = Cue(0, 2000, "{\\an8}<i>- Ż\nx\n- ab</i>".into(), None);
        let parts = dialog(&row, MARKERS, Some((25, 1))).unwrap();
        assert_eq!(parts[0].2, "{\\an8}<i>Ż\nx</i>");
        assert_eq!(parts[1].2, "{\\an8}<i>ab</i>");
        assert_eq!(parts[1].0, 1000);
    }
    #[test]
    fn ass_roundtrip() {
        let input = r"[Events]
Format: Start, End, Style, Name, Text
Dialogue: 0:00:01.00,0:00:02.00,Main,Anna,{\an8}- A\N– BB";
        let (doc, rows) = crate::Ass::parse(input).unwrap();
        let parts = dialog(&rows[0], MARKERS, Some((25, 1))).unwrap();
        let (_, read) = crate::Ass::parse(&doc.encode(&parts)).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].1, 1330);
        assert_eq!(read[1].0, 1330);
        assert_eq!(read[1].2, r"{\an8}BB");
        assert_eq!(read[1].3.as_ref().unwrap().style, "Main");
    }
    #[test]
    fn short_and_single() {
        for text in ["- A\n- B", "- A\nB", "A\n- B"] {
            assert!(dialog(&Cue(0, 40, text.into(), None), MARKERS, Some((25, 1))).is_none());
        }
    }
}
