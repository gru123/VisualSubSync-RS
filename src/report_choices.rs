//! Word-boundary candidates. Only plain single-speaker text is eligible.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub left: String,
    pub right: String,
    pub times: Option<(u64, u64)>,
}

pub fn choices(
    raw: &str,
    limit: u64,
    width: impl Fn(&str) -> f64,
    split: impl Fn(&str, &str) -> Option<(u64, u64)>,
) -> Vec<Choice> {
    if limit == 0
        || raw.len() > 2048
        || raw.contains(['<', '>', '{', '}', '\\', '[', ']'])
        || raw
            .lines()
            .any(|s| s.trim().is_empty() || s.trim_start().starts_with(['-', '–', '—', '−', '―']))
    {
        return vec![];
    }
    let flat = raw.replace('\n', " ");
    let breaks = ranked(&flat, limit.saturating_mul(2), &width);
    let mut out = vec![];
    for &(a, b, _) in &breaks {
        if width(a).max(width(b)) <= limit as f64 && raw != format!("{a}\n{b}") {
            out.push(Choice {
                left: a.into(),
                right: b.into(),
                times: None,
            });
            if out.len() == 2 {
                break;
            }
        }
    }
    let wrap = |s: &str| {
        if width(s) <= limit as f64 {
            return Some(s.to_owned());
        }
        ranked(s, limit, &width)
            .first()
            .map(|(a, b, _)| format!("{a}\n{b}"))
    };
    for (a, b, _) in breaks.into_iter().take(12) {
        if let Some(times) = split(a, b)
            && let (Some(left), Some(right)) = (wrap(a), wrap(b))
        {
            out.push(Choice {
                left,
                right,
                times: Some(times),
            });
            break;
        }
    }
    out
}

fn ranked<'a>(
    flat: &'a str,
    limit: u64,
    width: &impl Fn(&str) -> f64,
) -> Vec<(&'a str, &'a str, u64)> {
    let mut breaks = flat
        .match_indices(' ')
        .filter_map(|(i, _)| {
            let (a, b) = (&flat[..i], &flat[i + 1..]);
            if a.is_empty()
                || b.is_empty()
                || a.ends_with(char::is_whitespace)
                || b.starts_with(char::is_whitespace)
                || b.starts_with(['.', ',', '!', '?', ':', ';', '-', '–', '—'])
            {
                return None;
            }
            let (x, y) = (width(a), width(b));
            if x.max(y) > limit as f64 {
                return None;
            }
            Some((
                a,
                b,
                (x - y).abs() as u64
                    + if a.ends_with(['.', ',', '!', '?', ':', ';']) {
                        0
                    } else {
                        4
                    },
            ))
        })
        .collect::<Vec<_>>();
    breaks.sort_by_key(|t| t.2);
    breaks
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_can_wrap_both_halves() {
        let s = "One two three four five six seven eight";
        let out = choices(s, 11, |s| s.len() as f64, |_, _| Some((2300, 2380)));
        assert_eq!(out.len(), 1);
        let c = &out[0];
        let joined = format!("{} {}", c.left, c.right);
        assert!(c.times.is_some());
        assert_eq!(joined.replace('\n', " "), s);
        assert!(c.left.lines().chain(c.right.lines()).all(|s| s.len() <= 11));
    }
    #[test]
    fn word_boundaries_and_limits() {
        let options = choices(
            "One two three four",
            10,
            |s| s.len() as f64,
            |_, _| Some((1000, 1080)),
        );
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].left, "One two");
        assert!(options[0].times.is_none());
        assert_eq!(options[1].times, Some((1000, 1080)));
        for s in [
            "- Yes\n- No",
            "<i>Long words</i>",
            "{tag} Word",
            "Unbreakable",
            "One two\nthree four",
        ] {
            assert!(choices(s, 10, |v| v.len() as f64, |_, _| None).is_empty());
        }
    }
}
