use super::Cue;
pub type Clip = (u64, u64);

// Seek both workers to the same point. All intermediate times are clip-relative.
pub fn input(cmd: &mut std::process::Command, path: &std::path::Path, clip: Option<Clip>) {
    cmd.args(["-nostdin", "-v", "error", "-xerror"]);
    if let Some((a, _)) = clip {
        cmd.arg("-ss").arg(format!("{a}ms"));
    }
    cmd.arg("-i").arg(path);
    if let Some((a, b)) = clip {
        cmd.arg("-t").arg(format!("{}ms", b - a));
    }
}

pub fn restore_times(lines: &mut Vec<(u64, u64, String)>, (start, end): Clip) {
    for (a, b, _) in lines.iter_mut() {
        *a += start;
        *b = (*b + start).min(end);
    }
    lines.retain(|(a, b, _)| a < b);
}
pub fn bounds(rows: &[Cue], (a, b): Clip) -> Option<std::ops::Range<usize>> {
    if !rows.is_sorted_by_key(|r| r.0) {
        return None;
    }
    let first = rows.partition_point(|r| r.0 < a);
    let end = rows.partition_point(|r| r.0 < b);
    if a >= b || rows[..first].iter().any(|r| r.1 > a) || rows[first..end].iter().any(|r| r.1 > b) {
        return None;
    }
    Some(first..end)
}

pub fn replace(rows: &mut Vec<Cue>, range: std::ops::Range<usize>, mut new: Vec<Cue>) -> usize {
    let first = range.start;
    // ASS encoding requires nondecreasing Dialogue line numbers, including insertions in gaps.
    let old = &rows[range];
    let mut i = 0;
    for cue in &mut new {
        while i + 1 < old.len() && old[i + 1].0 <= cue.0 {
            i += 1;
        }
        let source = old
            .get(i)
            .or_else(|| rows.get(first))
            .or_else(|| rows.last());
        cue.3 = source.and_then(|r| r.3.clone());
        if let Some(e) = &mut cue.3 {
            e.scene = false;
            if old.is_empty() || old[i].1 <= cue.0 || old[i].0 >= cue.1 {
                e.actor.clear();
            }
        }
    }
    for row in old.iter().filter(|r| r.3.as_ref().is_some_and(|e| e.scene)) {
        if let Some(e) = new
            .iter_mut()
            .min_by_key(|r| r.0.abs_diff(row.0))
            .and_then(|r| r.3.as_mut())
        {
            e.scene = true;
        }
    }
    rows.splice(first..first + old.len(), new);
    first
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cue(a: u64, b: u64) -> Cue {
        Cue(a, b, "text".into(), None)
    }
    #[test]
    fn clip_time() {
        let mut lines = vec![
            (0, 800, "A".into()),
            (850, 1010, "B".into()),
            (1010, 1030, "C".into()),
        ];
        restore_times(&mut lines, (90321, 91321));
        assert_eq!(
            lines,
            [(90321, 91121, "A".into()), (91171, 91321, "B".into())]
        );
    }
    #[test]
    fn boundaries() {
        let rows = [cue(100, 300), cue(400, 900)];
        assert_eq!(bounds(&rows, (300, 400)), Some(1..1));
        assert_eq!(bounds(&rows, (300, 900)), Some(1..2));
        assert_eq!(bounds(&rows, (200, 400)), None);
        assert_eq!(bounds(&rows, (300, 800)), None);
    }
    #[test]
    fn preserve_ass() {
        let mut rows = vec![cue(0, 100), cue(200, 500), cue(600, 800)];
        for (i, row) in rows.iter_mut().enumerate() {
            row.3 = Some(vss_dark::ass::Event {
                line: i,
                actor: "Anna".into(),
                style: "Default".into(),
                voice: None,
                delivery: Default::default(),
                scene: i == 1,
            });
        }
        let old = rows.clone();
        assert_eq!(
            replace(&mut rows, 1..2, vec![cue(210, 330), cue(350, 480)]),
            1
        );
        assert_eq!(rows[0], old[0]);
        assert_eq!(rows[3], old[2]);
        assert!(rows[1].3.as_ref().unwrap().scene);
        assert!(!rows[2].3.as_ref().unwrap().scene);
        assert_eq!(rows[2].3.as_ref().unwrap().actor, "Anna");
        replace(&mut rows, 1..1, vec![cue(110, 190)]);
        assert!(rows[1].3.as_ref().unwrap().actor.is_empty());
    }
}
