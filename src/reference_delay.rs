//! Only the in-memory copy of an original moves. Never change its source file.
use crate::Cue;

// Original files use source timecodes. The waveform starts at program time zero.
pub(super) fn program_range(cue: &Cue, tc: u64) -> Option<(u64, u64)> {
    (cue.1 > tc).then(|| (cue.0.saturating_sub(tc), cue.1 - tc))
}

#[derive(Clone, Copy)]
pub(super) enum Change {
    Set(i64),
    Undo,
    Redo,
}

#[derive(Default)]
pub(super) struct Delay {
    pub ms: i64,
    undo: Vec<i64>,
    redo: Vec<i64>,
}

impl Delay {
    pub fn target(&self, change: Change) -> Option<i64> {
        match change {
            Change::Set(value) => Some(value),
            Change::Undo => self.undo.last().copied(),
            Change::Redo => self.redo.last().copied(),
        }
        .filter(|&value| value != self.ms)
    }

    pub fn apply(&mut self, rows: &mut [Cue], change: Change) -> bool {
        let Some(next) = self.target(change) else {
            return false;
        };
        let Some(delta) = next.checked_sub(self.ms) else {
            return false;
        };
        if rows.is_empty()
            || rows.iter().any(|r| {
                r.0.checked_add_signed(delta).is_none()
                    || r.1
                        .checked_add_signed(delta)
                        .is_none_or(|end| end >= 36_000_000_000)
            })
        {
            return false;
        }
        for r in rows {
            r.0 = r.0.checked_add_signed(delta).unwrap();
            r.1 = r.1.checked_add_signed(delta).unwrap();
        }
        match change {
            Change::Set(_) => {
                self.undo.push(self.ms);
                self.redo.clear();
            }
            Change::Undo => {
                self.undo.pop();
                self.redo.push(self.ms);
            }
            Change::Redo => {
                self.redo.pop();
                self.undo.push(self.ms);
            }
        }
        self.ms = next;
        true
    }
}

pub(super) fn append(data: &mut String, offsets: [i64; 2]) {
    if offsets != [0, 0] {
        data.push_str(&format!(
            "\r\n[ReferenceDelayMs]\r\n1={}\r\n2={}\r\n",
            offsets[0], offsets[1]
        ));
    }
}

pub(super) fn read(data: &str) -> [i64; 2] {
    let mut offsets = [0; 2];
    for line in data
        .lines()
        .skip_while(|s| s.trim() != "[ReferenceDelayMs]")
        .skip(1)
        .take_while(|s| !s.trim_start().starts_with('['))
    {
        if let Some((key, value)) = line.split_once('=') {
            let i = match key {
                "1" => 0,
                "2" => 1,
                _ => continue,
            };
            offsets[i] = value.parse().unwrap_or_default();
        }
    }
    offsets
}

#[cfg(test)]
mod tests {
    use super::{Change::*, *};
    #[test]
    fn program_timecode_is_independent_of_delay() {
        let mut rows = [Cue(36_001_000, 36_002_000, "A".into(), None)];
        let mut delay = Delay::default();
        assert!(delay.apply(&mut rows, Set(-500)));
        assert_eq!(program_range(&rows[0], 36_000_000), Some((500, 1500)));
        assert_eq!(program_range(&rows[0], 36_001_000), Some((0, 500)));
        assert_eq!(program_range(&rows[0], 36_002_000), None);
    }

    #[test]
    fn shift_and_branch() {
        let mut rows = [
            Cue(200, 800, "A".into(), None),
            Cue(900, 1300, "B".into(), None),
        ];
        let mut delay = Delay::default();
        assert!(delay.apply(&mut rows, Set(-200)));
        assert_eq!((rows[0].0, rows[1].1), (0, 1100));
        assert!(!delay.apply(&mut rows, Set(-201)));
        assert!(!delay.apply(&mut rows, Set(i64::MAX)));
        assert_eq!(rows[1].1, 1100);
        assert!(delay.apply(&mut rows, Undo));
        assert_eq!(rows[0].0, 200);
        assert!(delay.apply(&mut rows, Redo));
        assert!(delay.apply(&mut rows, Set(0)));
        assert!(delay.apply(&mut rows, Undo));
        assert!(delay.apply(&mut rows, Set(400)));
        assert_eq!(rows[1].1, 1700);
        assert!(!delay.apply(&mut rows, Redo));
    }
    #[test]
    fn independent_project_offsets() {
        let mut data = String::from("[ActorShortcuts]\n1=100\n");
        assert_eq!(read(&data), [0, 0]);
        append(&mut data, [-140, 95]);
        data.push_str("[Other]\n2=200");
        assert_eq!(read(&data), [-140, 95]);
    }
}
