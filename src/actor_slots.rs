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
        if self.0.len() == 9 {
            return;
        }
        let mut counts = BTreeMap::new();
        for name in names.filter(|s| !s.trim().is_empty()) {
            *counts.entry(name).or_insert(0usize) += 1;
        }
        let mut ranked: Vec<_> = counts.into_iter().collect();
        ranked.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        for (name, _) in ranked {
            if !self.0.iter().any(|s| s == name) {
                self.0.push(name.to_owned());
                if self.0.len() == 9 {
                    break;
                }
            }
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
        slots.fill(["C", "C", "D", "E", "F", "G", "H", "I", "J"].into_iter());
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
        saved.fill(["A=B", "A=B", "C"].into_iter());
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
    fn prefix_completion() {
        let names = ["STEFANIA", "STEFAN", "ŁUKASZ"].map(String::from);
        assert_eq!(matches(&names, "ste"), ["STEFAN", "STEFANIA"]);
        assert_eq!(matches(&names, "łu"), ["ŁUKASZ"]);
        assert!(matches(&names, "new").is_empty());
    }
}
