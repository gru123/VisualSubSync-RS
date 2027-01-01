use std::collections::BTreeMap;

#[derive(Default, Clone)]
pub(super) struct Slots(Vec<String>);

impl Slots {
    pub fn append(&self, data: &mut String) {
        if self.0.is_empty() {
            return;
        }
        data.push_str("\r\n[ActorShortcuts]\r\n");
        for (i, name) in self.0.iter().enumerate() {
            if name.is_empty() {
                continue;
            }
            data.push_str(&format!("{}={}\r\n", i + 1, name));
        }
    }

    pub fn restore(data: &str, ass: bool) -> Self {
        let mut slots = Vec::new();
        for line in data
            .lines()
            .skip_while(|s| s.trim() != "[ActorShortcuts]")
            .skip(1)
            .take_while(|s| !s.trim_start().starts_with('['))
        {
            let Some((key, name)) = line.split_once('=') else {
                continue;
            };
            let Ok(n @ 1..=9) = key.parse::<usize>() else {
                continue;
            };
            if name.trim().is_empty() || name.contains('\r') || (ass && name.contains(',')) {
                continue;
            }
            if slots.len() < n {
                slots.resize(n, String::new());
            }
            slots[n - 1] = name.to_owned();
        }
        Self(slots)
    }

    pub fn fill<'a>(&mut self, names: impl Iterator<Item = &'a str>) {
        let mut counts = BTreeMap::new();
        for name in names.filter(|s| !s.trim().is_empty()) {
            *counts.entry(name).or_insert(0usize) += 1;
        }
        for name in &mut self.0 {
            if counts.remove(name.as_str()).is_none() {
                name.clear();
            }
        }
        let mut ranked: Vec<_> = counts.into_iter().collect();
        ranked.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        let mut free = ranked.into_iter().map(|(name, _)| name.to_owned());
        for slot in self.0.iter_mut().filter(|s| s.is_empty()) {
            let Some(name) = free.next() else { break };
            *slot = name;
        }
        self.0.extend(free.take(9 - self.0.len()));
        while self.0.last().is_some_and(String::is_empty) {
            self.0.pop();
        }
    }

    pub fn get(&self, n: usize) -> Option<&str> {
        self.0
            .get(n.checked_sub(1)?)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
    }

    pub fn rename(&mut self, from: &str, to: &str) {
        for name in &mut self.0 {
            if name == from {
                *name = to.to_owned();
            }
        }
    }

    pub fn label(&self, name: &str) -> String {
        match self.0.iter().position(|s| s == name) {
            Some(i) => format!("{name}    Alt+{}", i + 1),
            None => name.to_owned(),
        }
    }
}

pub(super) fn matches<'a>(names: &'a [String], query: &str) -> Vec<&'a str> {
    let prefix = query.trim().to_lowercase();
    let mut found: Vec<_> = names
        .iter()
        .map(String::as_str)
        .filter(|s| s.to_lowercase().starts_with(&prefix))
        .collect();
    found.sort_by_key(|s| (s.to_lowercase() != prefix, s.len()));
    found.truncate(6);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_numbers() {
        let mut slots = Slots::default();
        slots.fill(["B", "A", "B", "", "  ", "C"].into_iter());
        assert_eq!(slots.get(1), Some("B"));
        assert_eq!(slots.get(2), Some("A"));
        slots.fill(["A", "B", "C", "C", "D", "E", "F", "G", "H", "I", "J"].into_iter());
        slots.rename("B", "Bob");
        assert_eq!(slots.get(1), Some("Bob"));
        assert_eq!(slots.get(9), Some("I"));
        assert_eq!(slots.get(10), None);
        assert_eq!(slots.label("C"), "C    Alt+3");
    }
    #[test]
    fn project_shortcuts_survive_frequency_changes() {
        let mut a = Slots::default();
        a.fill(["Łukasz", "Łukasz", "A=B"].into_iter());
        let mut data = String::from("[VisualSubsyncRS]\r\n");
        a.append(&mut data);
        data.push_str("[Other]\r\n1=Wrong\r\n");
        let mut saved = Slots::restore(&data, false);
        saved.fill(["A=B", "A=B", "C", "Łukasz"].into_iter());
        assert_eq!(saved.get(1), Some("Łukasz"));
        assert_eq!(saved.get(2), Some("A=B"));
        assert_eq!(saved.get(3), Some("C"));
        let other = Slots::restore("[ActorShortcuts]\n2=Sam\n10=Bad\n1=a,b", true);
        assert_eq!(other.get(1), None);
        assert_eq!(other.get(2), Some("Sam"));
        assert_eq!(other.get(10), None);
        assert_eq!(Slots::restore("", false).get(1), None);
    }

    #[test]
    fn vacancies_keep_other_numbers() {
        let mut a = Slots::default();
        a.fill(["A", "B", "C", "D", "E", "F", "G", "H", "I"].into_iter());
        a.fill(["A", "C", "D", "E", "F", "G", "H", "I", "X", "Y", "Y"].into_iter());
        assert_eq!(a.get(2), Some("Y"));
        assert_eq!(a.get(9), Some("I"));
        a.fill(["A", "C"].into_iter());
        let mut data = String::new();
        a.append(&mut data);
        let mut b = Slots::restore(&data, false);
        assert_eq!(b.get(2), None);
        assert_eq!(b.get(3), Some("C"));
        b.fill(["A", "C", "Z"].into_iter());
        assert_eq!(b.get(2), Some("Z"));
    }
    #[test]
    fn prefix_completion() {
        let names = ["STEFANIA", "STEFAN", "ŁUKASZ"].map(String::from);
        assert_eq!(matches(&names, "ste"), ["STEFAN", "STEFANIA"]);
        assert_eq!(matches(&names, "łu"), ["ŁUKASZ"]);
        assert!(matches(&names, "new").is_empty());
    }
}
