//! Waveform and playback use master indices even in a single delivery.
use crate::srt::{Cue, Delivery};

#[derive(Clone, Copy)]
pub struct Track(pub Option<bool>);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Field {
    #[default]
    Text,
    Actor,
}
impl Field {
    pub fn value(self, row: &Cue) -> &str {
        match self {
            Self::Text => &row.2,
            Self::Actor => row.3.as_ref().map_or("", |e| e.actor.as_str()),
        }
    }
}

impl Track {
    pub fn has_actors(self, rows: &[Cue]) -> bool {
        self.rows(rows)
            .any(|(_, row)| !Field::Actor.value(row).trim().is_empty())
    }

    pub fn next_view(self) -> Option<bool> {
        match self.0 {
            None => Some(false),
            Some(false) => Some(true),
            Some(true) => None,
        }
    }

    pub fn view_counts(rows: &[Cue]) -> [usize; 3] {
        let mut counts = [rows.len(), 0, 0];
        for cue in rows {
            let delivery = cue.delivery();
            counts[1] += usize::from(delivery.includes(false));
            counts[2] += usize::from(delivery.includes(true));
        }
        counts
    }

    pub fn shows(self, cue: &Cue) -> bool {
        self.0.is_none_or(|f| cue.delivery().includes(f))
    }

    pub fn rows(self, rows: &[Cue]) -> impl Iterator<Item = (usize, &Cue)> {
        rows.iter().enumerate().filter(move |(_, c)| self.shows(c))
    }

    pub fn matches<'a>(
        self,
        rows: &'a [Cue],
        pattern: &'a regex::Regex,
        field: Field,
    ) -> impl Iterator<Item = (usize, &'a Cue)> {
        self.rows(rows)
            .filter(move |(_, r)| pattern.is_match(field.value(r)))
    }

    pub fn hit(self, rows: &[Cue], t: u64) -> Option<usize> {
        self.rows(rows)
            .find(|(_, c)| c.0 <= t && t < c.1)
            .map(|(i, _)| i)
    }

    pub fn next(self, rows: &[Cue], i: usize) -> Option<usize> {
        let start = i.checked_add(1)?;
        rows.get(start..)?
            .iter()
            .position(|c| self.shows(c))
            .map(|n| start + n)
    }

    pub fn previous(self, rows: &[Cue], i: usize) -> Option<usize> {
        rows.get(..i)?.iter().rposition(|r| self.shows(r))
    }

    pub fn after_delete(self, rows: &[Cue], i: usize) -> Option<usize> {
        rows[i..]
            .iter()
            .position(|c| self.shows(c))
            .map(|n| i + n)
            .or_else(|| self.previous(rows, i))
    }

    pub fn prior_end(self, rows: &[Cue], i: usize) -> Option<u64> {
        self.rows(&rows[..i]).map(|(_, r)| r.1).max()
    }

    // Check the whole interleaved sequence before committing any times.
    pub fn shifted_tail(self, original: &[Cue], shifted: Vec<Cue>) -> Option<Vec<Cue>> {
        if self.0.is_none() {
            return Some(shifted);
        }
        let mut shifted = shifted.into_iter();
        let mut result = Vec::with_capacity(original.len());
        for row in original {
            let cue = if self.shows(row) {
                shifted.next()?
            } else {
                row.clone()
            };
            result.push(cue);
        }
        shifted.next().is_none().then_some(result)
    }

    pub fn insertion_bounds(self, rows: &[Cue], i: usize) -> (Option<u64>, Option<u64>) {
        let prev = if self.0.is_some() {
            self.prior_end(rows, i)
        } else {
            i.checked_sub(1).map(|p| rows[p].1)
        };
        let next = rows[i..].iter().find(|r| self.shows(r)).map(|r| r.0);
        (prev, next)
    }

    pub fn insert(self, rows: &mut Vec<Cue>, slot: usize, mut cue: Cue) -> usize {
        self.assign_new(&mut cue);
        let pos = if self.0.is_some() {
            rows.partition_point(|r| r.0 <= cue.0)
        } else {
            slot
        };
        // ASS encoding walks the source Dialogue lines in order. Prefer an
        // adjacent template with the original style when crossing hidden rows.
        if pos != slot
            && cue.is_ass()
            && let Some(event) = &mut cue.3
        {
            let adjacent = [pos.checked_sub(1).and_then(|i| rows.get(i)), rows.get(pos)];
            if let Some(template) = adjacent
                .into_iter()
                .flatten()
                .filter_map(|r| r.3.as_ref())
                .min_by_key(|e| e.style != event.style)
            {
                event.line = template.line;
                event.style.clone_from(&template.style);
            }
        }
        rows.insert(pos, cue);
        pos
    }

    pub fn assign_new(self, cue: &mut Cue) {
        match self.0 {
            Some(true) => cue.ensure_actor().delivery = Delivery::ForcedOnly,
            Some(false) if cue.3.is_some() => cue.ensure_actor().delivery = Delivery::Regular,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> [Cue; 4] {
        use Delivery::*;
        [
            (0, 3000, Regular),
            (0, 900, ForcedOnly),
            (1000, 1400, ForcedOnly),
            (2000, 3500, Both),
        ]
        .map(|(a, b, d)| {
            let mut c = Cue(a, b, String::new(), None);
            c.ensure_actor().delivery = d;
            c
        })
    }
    #[test]
    fn view_counts_and_cycle() {
        assert_eq!(Track::view_counts(&sample()), [4, 2, 3]);
        assert_eq!(Track::view_counts(&[]), [0; 3]);
        let mut track = Track(None);
        for expected in [Some(false), Some(true), None] {
            track = Track(track.next_view());
            assert_eq!(track.0, expected);
        }
    }

    #[test]
    fn actor_search_respects_delivery() {
        let mut rows = sample();
        let all = Track(None);
        rows[1].2 = "JAN".into();
        assert!(!all.has_actors(&rows));
        rows[0].ensure_actor().actor = "JAN".into();
        assert!(all.has_actors(&rows));
        assert!(!Track(Some(true)).has_actors(&rows));
        let re = regex::Regex::new("JAN").unwrap();
        assert_eq!(all.matches(&rows, &re, Field::Actor).next().unwrap().0, 0);
        assert_eq!(all.matches(&rows, &re, Field::Text).next().unwrap().0, 1);
    }

    #[test]
    fn search_and_replace_preserve_master_indices() {
        let mut rows = sample();
        for r in &mut rows {
            r.2 = "Sign 42".into();
        }
        let re = regex::Regex::new(r"Sign (\d+)").unwrap();
        let edits: Vec<_> = Track(Some(true))
            .matches(&rows, &re, Field::Text)
            .map(|(i, r)| (i, re.replace_all(&r.2, "FN $1").into_owned()))
            .collect();
        for (i, text) in edits {
            rows[i].2 = text;
        }
        assert_eq!(
            rows.each_ref().map(|r| r.2.as_str()),
            ["Sign 42", "FN 42", "FN 42", "FN 42"]
        );
        assert_eq!(
            Track(Some(false))
                .matches(&rows, &re, Field::Text)
                .map(|(i, _)| i)
                .collect::<Vec<_>>(),
            [0]
        );
        assert_eq!(
            Track(Some(true)).matches(&rows, &re, Field::Text).count(),
            0
        );
    }
    #[test]
    fn hit_and_playback_skip_hidden_rows() {
        let rows = sample();
        let regular = Track(Some(false));
        let forced = Track(Some(true));
        assert_eq!(regular.hit(&rows, 500), Some(0));
        assert_eq!(forced.hit(&rows, 500), Some(1));
        assert_eq!(forced.hit(&rows, 900), None);
        assert_eq!(regular.next(&rows, 0), Some(3));
        assert_eq!(regular.previous(&rows, 3), Some(0));
        assert_eq!(forced.previous(&rows, 1), None);
        assert_eq!(forced.next(&rows, 3), None);
        assert_eq!(Track(None).next(&rows, 0), Some(1));
    }
    #[test]
    fn drag_and_delete_use_the_selected_version() {
        let rows = sample();
        let forced = Track(Some(true));
        assert_eq!(forced.prior_end(&rows, 3), Some(1400));
        assert_eq!(Track(None).prior_end(&rows, 3), Some(3000));
        assert_eq!(forced.after_delete(&rows[..1], 1), None);
        assert_eq!(Track(Some(false)).after_delete(&rows[..3], 2), Some(0));
        assert_eq!(forced.after_delete(&rows, 0), Some(1));
    }
    #[test]
    fn shift_keeps_hidden_times_across_crossings() {
        let rows = sample();
        let view = Track(Some(false));
        let mut shifted = vec![rows[0].clone(), rows[3].clone()];
        shifted[0].1 += 200;
        shifted[1].0 += 200;
        let result = view.shifted_tail(&rows, shifted.clone()).unwrap();
        assert_eq!(result[1..3], rows[1..3]);
        assert_eq!(result[3].0, 2200);
        shifted[0].0 = 1;
        let mut result = view.shifted_tail(&rows, shifted).unwrap();
        let mut active = 0;
        crate::row_order::by_start(
            &mut result,
            |r| r.0,
            &mut active,
            &mut Default::default(),
            &mut [],
        );
        assert_eq!(result[0], rows[1]);
        assert_eq!(result[active].0, 1);
        let forced = Track(Some(true));
        let mut shifted: Vec<_> = forced.rows(&rows).map(|(_, r)| r.clone()).collect();
        shifted[0].0 = 100;
        let result = forced.shifted_tail(&rows, shifted).unwrap();
        assert_eq!(result[0], rows[0]);
        assert_eq!(result[1].0, 100);
    }
    #[test]
    fn insertion_preserves_ass_order() {
        let input = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.00,0:00:01.00,Default,A,0,0,0,,First\nDialogue: 0,0:00:01.01,0:00:03.00,Sign,B,0,0,0,,Hidden\nDialogue: 0,0:00:04.00,0:00:05.00,Default,C,0,0,0,,Last";
        let (doc, mut rows) = crate::Ass::parse(input).unwrap();
        rows[1].ensure_actor().delivery = Delivery::ForcedOnly;
        let cue = Cue(1100, 2000, "Added".into(), rows[0].3.clone());
        assert_eq!(Track(Some(false)).insert(&mut rows, 1, cue), 2);
        let (_, read) = crate::Ass::parse(&doc.encode(&rows)).unwrap();
        assert_eq!(
            read.iter().map(|r| r.2.as_str()).collect::<Vec<_>>(),
            ["First", "Hidden", "Added", "Last"]
        );
        assert_eq!(read[2].3.as_ref().unwrap().style, "Default");
    }
    #[test]
    fn insertion_ignores_the_other_delivery() {
        let rows = sample();
        assert_eq!(
            Track(Some(true)).insertion_bounds(&rows, 2),
            (Some(900), Some(1000))
        );
        assert_eq!(
            Track(Some(false)).insertion_bounds(&rows, 1),
            (Some(3000), Some(2000))
        );
        assert_eq!(
            Track(None).insertion_bounds(&rows, 1),
            (Some(3000), Some(0))
        );
        assert_eq!(
            Track(Some(true)).insertion_bounds(&rows[..1], 0),
            (None, None)
        );
    }
    #[test]
    fn new_cue_belongs_to_the_active_version() {
        let mut c = Cue(1, 2, String::new(), None);
        Track(Some(true)).assign_new(&mut c);
        assert_eq!(c.delivery(), Delivery::ForcedOnly);
        Track(Some(false)).assign_new(&mut c);
        assert_eq!(c.delivery(), Delivery::Regular);
    }
}
