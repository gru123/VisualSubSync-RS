#[path = "nf_guides.rs"]
pub mod guides;

// Netflix Timed Text Style Guide: Subtitle Timing Guidelines.
// Work in frames: consecutive frame boundaries may alternate between 41 and 42 ms.
#[derive(Clone, Copy)]
pub struct Timing((u64, u64));

impl Timing {
    pub fn new(rate: Option<(u64, u64)>) -> Self {
        Self(rate.filter(|&(n, d)| n > 0 && d > 0).unwrap_or((24, 1)))
    }
    fn frames(self, ms: i64) -> i64 {
        crate::metrics::frames(ms, self.0)
    }
    fn minimum(self) -> u64 {
        let (n, d) = self.0;
        // General Requirements § Duration (5/6 s, 20 frames at 24 fps).
        (5 * n).div_ceil(6 * d)
    }
    fn half_second(self) -> i64 {
        let (n, d) = self.0;
        n.div_ceil(2 * d) as i64
    }
    fn millis(self, frames: u64) -> u64 {
        let (n, d) = self.0;
        (frames * 1000 * d + n / 2) / n
    }
    pub fn min_ms(self) -> u64 {
        self.millis(self.minimum())
    }
    // A hard lower bound of 67 ms would reject some two-frame gaps at 30 fps.
    pub fn gap_floor_ms(self) -> u64 {
        let (n, d) = self.0;
        2000 * d / n
    }
    pub fn gap_ms(self) -> u64 {
        self.millis(2)
    }
    pub fn short(self, ms: u64) -> bool {
        self.frames(ms as i64) < self.minimum() as i64
    }
    pub fn minimum_ms(self, japanese: bool) -> u64 {
        if japanese { 500 } else { self.min_ms() }
    }

    pub fn too_short(self, ms: u64, japanese: bool) -> bool {
        if japanese { ms < 500 } else { self.short(ms) }
    }

    pub fn gap_warning(self, ms: i64) -> bool {
        let frames = self.frames(ms);
        frames != 2 && frames < self.half_second()
    }
    pub fn zones(self) -> [u64; 3] {
        [500, 500, 0]
    }

    // Only close a short break by extending the out-time. Never move an
    // in-time, shorten dialogue, cross a cut or create a new cut warning.
    pub fn close_gap(self, start: u64, end: u64, next: u64, cuts: &[u64], max: u64) -> Option<u64> {
        let gap = self.frames(next as i64 - end as i64);
        if !(3..self.half_second()).contains(&gap) {
            return None;
        }
        let stop = self.millis(self.frames(next as i64).checked_sub(2)?.try_into().ok()?);
        if stop <= end
            || stop >= next
            || (max != 0 && stop - start > max)
            || self.gap_warning((next - stop) as i64)
            || cuts
                .get(cuts.partition_point(|&c| c < end))
                .is_some_and(|&c| c <= stop)
            || self.near_cut(cuts, stop, true)
        {
            return None;
        }
        Some(stop)
    }

    // The half-second boundary is inclusive when dialogue spans a cut.
    fn landmarks(self, cut: u64, end: bool) -> [u64; 3] {
        let half = self.millis(self.half_second() as u64);
        [
            cut.saturating_sub(half),
            if end {
                cut.saturating_sub(self.gap_ms())
            } else {
                cut
            },
            cut.saturating_add(half),
        ]
    }

    pub fn snap(
        self,
        cuts: &[u64],
        t: u64,
        end: bool,
        radius: u64,
        lo: u64,
        hi: u64,
    ) -> Option<u64> {
        let half = self.millis(self.half_second() as u64);
        let reach = half.saturating_add(radius);
        let left = cuts.partition_point(|&c| c < t.saturating_sub(reach));
        let right = cuts.partition_point(|&c| c <= t.saturating_add(reach));
        let inside = self.near_cut(cuts, t, end);
        cuts[left..right]
            .iter()
            .flat_map(|&c| self.landmarks(c, end))
            .filter(|&v| {
                (lo..=hi).contains(&v)
                    && (inside || v.abs_diff(t) <= radius)
                    && !self.near_cut(cuts, v, end)
            })
            .min_by_key(|&v| v.abs_diff(t))
    }

    pub fn proposals(
        self,
        times: (u64, u64),
        prev: Option<u64>,
        next: Option<u64>,
        cuts: &[u64],
        japanese: bool,
        cps_ms: u64,
    ) -> Vec<(u64, u64)> {
        let (a, b) = times;
        let mut starts = vec![a];
        let mut ends = vec![b];
        for (t, end, values) in [(a, false, &mut starts), (b, true, &mut ends)] {
            let at = cuts.partition_point(|&c| c < t.saturating_sub(550));
            for &cut in cuts[at..].iter().take_while(|&&c| c <= t + 550) {
                values.extend(self.landmarks(cut, end));
            }
        }
        let half = self.millis(self.half_second() as u64);
        for gap in [self.gap_ms(), half] {
            if let Some(p) = prev {
                starts.push(p + gap)
            }
            if let Some(n) = next {
                ends.push(n.saturating_sub(gap))
            }
        }
        let min = self.minimum_ms(japanese).max(cps_ms);
        // A cut or a gap can move one edge and invalidate the original duration.
        // Derive the opposite edge from each anchor, including the original length.
        let mut choices = Vec::new();
        let mut consider = |start: u64, stop: u64| {
            if (start, stop) == times
                || start.abs_diff(a) > 1000
                || stop.abs_diff(b) > 1000
                || stop <= start
                || stop >= 36_000_000_000
                || stop - start > guides::MAX_MS
                || self.too_short(stop - start, japanese)
                || stop - start < cps_ms
                || self.near_cut(cuts, start, false)
                || self.near_cut(cuts, stop, true)
                || prev.is_some_and(|p| self.gap_warning(start as i64 - p as i64))
                || next.is_some_and(|n| self.gap_warning(n as i64 - stop as i64))
            {
                return;
            }
            choices.push((start, stop));
        };
        for &start in &starts {
            for &stop in &ends {
                consider(start, stop);
            }
        }
        for len in [min, b.saturating_sub(a), guides::MAX_MS] {
            for &start in &starts {
                consider(start, start + len);
            }
            for &stop in &ends {
                consider(stop.saturating_sub(len), stop);
            }
        }
        choices.sort_unstable_by_key(|&(s, e)| (s.abs_diff(a) + e.abs_diff(b), s, e));
        choices.dedup();
        // The caller must enforce master row order before limiting the menu.
        choices
    }

    // Proximity alone cannot establish whether dialogue spans a cut.
    pub fn near_cut(self, cuts: &[u64], t: u64, end: bool) -> bool {
        let i = cuts.partition_point(|&c| c < t);
        cuts[i.saturating_sub(1)..(i + 1).min(cuts.len())]
            .iter()
            .min_by_key(|&&c| c.abs_diff(t))
            .is_some_and(|&c| {
                let delta = self.frames(t as i64 - c as i64);
                delta.abs() < self.half_second() && delta != if end { -2 } else { 0 }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_boundaries() {
        for (rate, min, half) in [
            ((24000, 1001), 20, 12),
            ((24, 1), 20, 12),
            ((25, 1), 21, 13),
            ((30000, 1001), 25, 15),
            ((30, 1), 25, 15),
            ((60, 1), 50, 30),
        ] {
            let t = Timing::new(Some(rate));
            assert!(t.short(t.millis(min - 1)));
            assert!(!t.short(t.millis(min)));
            for count in 0..=half + 1 {
                assert_eq!(
                    t.gap_warning(t.millis(count) as i64),
                    count != 2 && count < half
                );
            }
            assert!(t.gap_warning(-1));
        }
    }
    #[test]
    fn conservative_gap_fix() {
        let t = Timing::new(None);
        assert_eq!(t.close_gap(0, 1000, 1250, &[], 0), Some(1167));
        assert_eq!(t.close_gap(0, 1000, 1250, &[1250], 0), Some(1167));
        for cut in [1000, 1100, 1167, 1200] {
            assert_eq!(t.close_gap(0, 1000, 1250, &[cut], 0), None);
        }
        for next in [900, 1000, 1042, 1083, 1500] {
            assert_eq!(t.close_gap(0, 1000, next, &[], 0), None);
        }
        assert_eq!(t.close_gap(0, 1000, 1250, &[], 1100), None);
        assert_eq!(t.zones(), [500, 500, 0]);
    }

    #[test]
    fn landmarks_and_proposals() {
        let t = Timing::new(Some((25, 1)));
        assert_eq!(t.snap(&[2000], 1960, true, 12, 0, 5000), Some(1920));
        assert_eq!(t.snap(&[2000], 2040, false, 12, 0, 5000), Some(2000));
        assert_eq!(t.snap(&[2000], 2400, true, 12, 0, 5000), Some(2520));
        let picks = t.proposals(
            (2040, 3960),
            Some(1200),
            Some(4000),
            &[2000, 4000],
            false,
            0,
        );
        assert_eq!(picks[0], (2000, 3920));
        assert!(
            picks
                .iter()
                .all(|&(a, b)| !t.near_cut(&[2000, 4000], a, false)
                    && !t.near_cut(&[2000, 4000], b, true)
                    && !t.gap_warning(4000 - b as i64))
        );
        assert!(
            t.proposals((100, 400), None, Some(500), &[], false, 0)
                .is_empty()
        );
    }
    #[test]
    fn paired_edges_respect_cps_and_neighbours() {
        let t = Timing::new(Some((25, 1)));
        let picks = t.proposals((1960, 2840), Some(1920), Some(3600), &[2000], false, 880);
        assert!(picks.contains(&(2000, 2880)));
        let picks = t.proposals((3040, 3960), Some(2400), Some(4000), &[4000], false, 920);
        assert!(picks.contains(&(3000, 3920)));
        assert!(picks.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(
            t.proposals((1960, 2840), Some(1920), Some(2900), &[2000], false, 880)
                .is_empty()
        );
    }
    #[test]
    fn shot_review() {
        let ntsc = Timing::new(Some((30, 1)));
        assert_eq!(ntsc.gap_floor_ms(), 66);
        assert!(!ntsc.gap_warning(66) && !ntsc.gap_warning(67));
        let t = Timing::new(None);
        assert_eq!((t.min_ms(), t.gap_ms()), (833, 83));
        assert!(!t.near_cut(&[], 1000, false));
        let cuts = &[1000, 3000];
        assert!(!t.near_cut(cuts, 1000, false));
        assert!(!t.near_cut(cuts, 917, true));
        assert!(t.near_cut(cuts, 1000, true));
        assert!(t.near_cut(cuts, 3042, false));
        assert!(!t.near_cut(cuts, 2500, true));
    }
}
