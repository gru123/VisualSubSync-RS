use std::collections::BTreeSet;

// Index every cue by its old position so identical times and texts stay distinct.
pub fn by_start<T>(
    rows: &mut [T],
    start: impl Fn(&T) -> u64,
    active: &mut usize,
    selected: &mut BTreeSet<usize>,
    raw: &mut [(u64, u64)],
) -> bool {
    if rows.is_sorted_by_key(&start) {
        return false;
    }
    let mut order: Vec<_> = (0..rows.len()).collect();
    order.sort_by_key(|&old| start(&rows[old]));
    let mut dest = vec![0; rows.len()];
    for (new, old) in order.into_iter().enumerate() {
        dest[old] = new;
    }
    *active = dest[*active];
    *selected = selected
        .iter()
        .filter_map(|&old| dest.get(old).copied())
        .collect();
    for i in 0..rows.len() {
        while dest[i] != i {
            let j = dest[i];
            rows.swap(i, j);
            if raw.len() == rows.len() {
                raw.swap(i, j);
            }
            dest.swap(i, j);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crossing_and_ties() {
        let mut rows = [(30, 'a'), (10, 'b'), (10, 'c'), (20, 'd')];
        let mut raw = [(3, 4), (1, 2), (1, 3), (2, 3)];
        let mut active = 0;
        let mut selection = BTreeSet::from([0, 2]);
        assert!(by_start(
            &mut rows,
            |r| r.0,
            &mut active,
            &mut selection,
            &mut raw
        ));
        assert_eq!(rows.map(|r| r.1), ['b', 'c', 'd', 'a']);
        assert_eq!(raw, [(1, 2), (1, 3), (2, 3), (3, 4)]);
        assert_eq!(active, 3);
        assert_eq!(selection, BTreeSet::from([1, 3]));
        assert!(!by_start(
            &mut rows,
            |r| r.0,
            &mut active,
            &mut selection,
            &mut []
        ));
        rows[3].0 = 0;
        assert!(by_start(
            &mut rows,
            |r| r.0,
            &mut active,
            &mut selection,
            &mut []
        ));
        assert_eq!(active, 0);
        assert_eq!(selection, BTreeSet::from([0, 2]));
    }
}
