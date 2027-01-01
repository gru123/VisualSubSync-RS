//! Build local translation memory from explicitly linked projects.
use crate::{Cue, reference_tools::pairs, wave_track::Track};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) struct Entry {
    pub project: Arc<str>,
    index: usize,
    actor: String,
    slot: usize,
    views: u8,
    features: Vec<[char; 3]>,
    source: String,
    text: String,
}

#[derive(Clone, Debug)]
pub(super) struct Hit {
    pub source: String,
    pub text: String,
    pub score: usize,
    pub count: usize,
    pub project: Arc<str>,
    pub index: usize,
    pub actor: String,
    pub slot: usize,
    pub query: Arc<str>,
    pub changes: [Changes; 2],
    priority: (usize, bool, bool, bool),
}

fn normalize(s: &str) -> String {
    crate::metrics::clean(s, 0)
        .replace(['’', '‘', 'ʼ', '＇'], "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn actor(row: &Cue) -> &str {
    row.3.as_ref().map_or("", |e| e.actor.trim())
}

type Changes = Vec<std::ops::Range<usize>>;

// Align whole words, keeping signs and decimal fractions attached to numbers.
fn changes(current: &str, old: &str) -> [Changes; 2] {
    use std::sync::LazyLock;
    static TOKEN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[+−-]?\s*\d+(?:[.,]\d+)?|[\p{L}\p{M}]+|\S").unwrap());
    if current == old {
        return Default::default();
    }
    let tokens = |s: &str| {
        TOKEN
            .find_iter(s)
            .map(|m| {
                let v = m.as_str().trim_start();
                (
                    m.end() - v.len()..m.end(),
                    v.replace('−', "-").replace(char::is_whitespace, ""),
                )
            })
            .collect::<Vec<_>>()
    };
    let a = tokens(current);
    let b = tokens(old);
    let (n, m) = (a.len(), b.len());
    // Bound the alignment table even for a malformed, book-length cue.
    if n.max(m) > 512 {
        return [vec![0..current.len()], vec![0..old.len()]];
    }
    let mut lcs = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i].1 == b[j].1 {
                1 + lcs[i + 1][j + 1]
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = [vec![], vec![]];
    while i < n || j < m {
        if i < n && j < m && a[i].1 == b[j].1 {
            i += 1;
            j += 1;
        } else if j == m || (i < n && lcs[i + 1][j] >= lcs[i][j + 1]) {
            out[0].push(a[i].0.clone());
            i += 1;
        } else {
            out[1].push(b[j].0.clone());
            j += 1;
        }
    }
    out
}

fn episode(name: &str) -> &str {
    static CODE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)s[0-9]{1,3}e[0-9]{1,4}").unwrap());
    CODE.find(name).map_or(name, |m| m.as_str())
}

impl Hit {
    pub fn rank(&self) -> ((usize, bool, bool, bool), usize) {
        (self.priority, self.count)
    }
    pub fn visible(&self) -> bool {
        self.query
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(5)
            .count()
            >= 5
    }
    pub fn context(&self, local: &str, compact: bool) -> String {
        let project = Path::new(self.project.as_ref())
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(local);
        let project = if compact { episode(project) } else { project };
        let mut label = format!("{project} · #{}", self.index + 1);
        if !compact || self.slot != 0 {
            label.push_str(&format!(" · VO{}", self.slot + 1));
        }
        if !self.actor.is_empty() {
            label.push_str(" · ");
            label.push_str(&self.actor);
        }
        label
    }
    pub fn differences(&self) -> String {
        let mark = |s: &str, ranges: &Changes| {
            let mut out = String::new();
            let mut pos = 0;
            for r in ranges {
                out.push_str(&s[pos..r.start]);
                out.push('【');
                out.push_str(&s[r.clone()]);
                out.push('】');
                pos = r.end;
            }
            out.push_str(&s[pos..]);
            out
        };
        if self.score == 100 {
            self.source.clone()
        } else {
            format!(
                "{}\n↔ {}",
                mark(&self.query, &self.changes[0]),
                mark(&self.source, &self.changes[1])
            )
        }
    }
}

// Never cycle to a weaker translation after accepting a match from either original.
pub(super) fn automatic<'a>(
    hits: &'a [Vec<Hit>; 2],
    current: &str,
    only: Option<usize>,
) -> Option<(usize, &'a Hit)> {
    let mut best: Option<(usize, &Hit)> = None;
    for (slot, results) in hits.iter().enumerate() {
        for hit in results.iter().filter(|h| h.visible()) {
            if hit.text == current {
                return None;
            }
            if only.is_none_or(|i| i == slot) && best.is_none_or(|(_, h)| hit.rank() > h.rank()) {
                best = Some((slot, hit));
            }
        }
    }
    best
}

fn mask(track: Track) -> u8 {
    match track.0 {
        None => 1,
        Some(false) => 2,
        Some(true) => 4,
    }
}

pub(super) fn snapshot(originals: &[Vec<Cue>; 2], rows: &[Cue], tc: u64) -> Vec<Entry> {
    let mut result = Vec::new();
    for (slot, source) in originals.iter().enumerate() {
        if source.is_empty() {
            continue;
        }
        let mut entries = BTreeMap::new();
        for view in [None, Some(false), Some(true)] {
            let track = Track(view);
            for (i, s, t) in pairs(source, rows, tc, track) {
                if t.trim().is_empty() {
                    continue;
                }
                let entry = entries.entry((i, s, t)).or_insert_with(|| Entry {
                    project: Arc::from(""),
                    index: i,
                    actor: actor(&rows[i]).into(),
                    slot,
                    views: 0,
                    source: normalize(s),
                    features: grams(&normalize(s)),
                    text: t.into(),
                });
                entry.views |= mask(track);
            }
        }
        result.extend(entries.into_values());
    }
    result
}

// Multiset Dice on Unicode character trigrams also works for languages without spaces.
fn grams(s: &str) -> Vec<[char; 3]> {
    let chars: Vec<_> = s.to_lowercase().chars().take(513).collect();
    if !(6..=512).contains(&chars.len()) {
        return vec![];
    }
    let mut result: Vec<_> = chars.windows(3).map(|w| [w[0], w[1], w[2]]).collect();
    result.sort_unstable();
    result
}
fn similarity(query: &[[char; 3]], other: &[[char; 3]]) -> usize {
    if query.is_empty() {
        return 0;
    }
    if 200 * query.len().min(other.len()) < 70 * (query.len() + other.len()) {
        return 0;
    }
    let (mut i, mut j, mut same) = (0, 0, 0);
    while i < query.len() && j < other.len() {
        match query[i].cmp(&other[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                same += 1;
                i += 1;
                j += 1;
            }
        }
    }
    (200 * same / (query.len() + other.len())).min(99)
}

pub(super) fn lookup(
    source: &[Cue],
    rows: &[Cue],
    active: usize,
    tc: u64,
    track: Track,
    other: &[Entry],
    slot: usize,
) -> Vec<Hit> {
    if source.is_empty() {
        return vec![];
    }
    let local = pairs(source, rows, tc, track);
    let Some(&(_, query, _)) = local.iter().find(|r| r.0 == active) else {
        return vec![];
    };
    let query: Arc<str> = normalize(query).into();
    if query.is_empty() {
        return vec![];
    }
    let features = grams(&query);
    let current_actor = actor(&rows[active]);
    let mut results = BTreeMap::<&str, Hit>::new();
    let mut seen = std::collections::BTreeSet::new();
    let shared = other
        .iter()
        .filter(|e| e.views & mask(track) != 0)
        .map(|e| {
            (
                e.index,
                e.source.as_str(),
                e.text.as_str(),
                e.actor.as_str(),
                e.slot,
                Some(e),
            )
        });
    let local = local
        .into_iter()
        .filter(|r| r.0 != active)
        .map(|(i, s, t)| (i, s, t, actor(&rows[i]), slot, None));
    for (index, s, t, name, origin, entry) in local.chain(shared) {
        if t.trim().is_empty() {
            continue;
        }
        let normalized;
        let s = if entry.is_some() {
            s
        } else {
            normalized = normalize(s);
            &normalized
        };
        let score = if s == query.as_ref() {
            100
        } else if let Some(e) = entry {
            similarity(&features, &e.features)
        } else {
            similarity(&features, &grams(s))
        };
        if score < 70 {
            continue;
        }
        let priority = (
            score,
            entry.is_none(),
            !name.is_empty() && name == current_actor,
            origin == slot,
        );
        // Both original slots can describe one occurrence. Count the cue once.
        let id = entry.map(|e| e.project.as_ref());
        let first = seen.insert((id, index));
        let make = || Hit {
            source: s.into(),
            text: t.into(),
            score,
            count: 0,
            project: entry.map_or_else(|| Arc::from(""), |e| e.project.clone()),
            index,
            actor: name.into(),
            slot: origin,
            query: query.clone(),
            changes: Default::default(),
            priority,
        };
        let hit = results.entry(t).or_insert_with(make);
        if priority > hit.priority {
            let count = hit.count;
            *hit = make();
            hit.count = count;
        }
        hit.count += usize::from(first);
    }
    let mut hits: Vec<_> = results.into_values().collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.rank()));
    hits.truncate(20);
    for hit in &mut hits {
        hit.changes = changes(&hit.query, &hit.source);
    }
    hits
}

/// Traverse a series off the UI thread. Keep user-facing paths for relative links.
pub(super) fn discover(root: &Path, excluded: &[PathBuf]) -> (Vec<PathBuf>, Vec<String>) {
    use std::{collections::BTreeSet, fs};
    let identity = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let mut seen: BTreeSet<_> = excluded.iter().map(|p| identity(p)).collect();
    let mut dirs = vec![root.to_owned()];
    let mut visited = BTreeSet::new();
    let mut projects = vec![];
    let mut errors = vec![];
    while let Some(dir) = dirs.pop() {
        if !visited.insert(identity(&dir)) {
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) => {
                errors.push(format!("{} • {e}", dir.display()));
                continue;
            }
        };
        for entry in entries {
            let (path, kind) = match entry.and_then(|e| Ok((e.path(), e.file_type()?))) {
                Ok(pair) => pair,
                Err(e) => {
                    errors.push(format!("{} • {e}", dir.display()));
                    continue;
                }
            };
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("vssprj"))
                && seen.insert(identity(&path))
            {
                projects.push(path);
            }
        }
    }
    projects.sort();
    (projects, errors)
}

pub(super) fn append(data: &mut String, project: &Path, links: &[PathBuf]) {
    if links.is_empty() {
        return;
    }
    let folder = project.parent().unwrap_or(Path::new("."));
    data.push_str("\r\n[TranslationMemory]\r\n");
    for path in links.iter().filter(|p| p.as_path() != project) {
        // Keep sibling episode directories portable. Use absolute paths across drives.
        let relative = folder
            .ancestors()
            .enumerate()
            .find_map(|(levels, base)| {
                if base.file_name().is_none() {
                    return None;
                }
                let tail = path.strip_prefix(base).ok()?;
                let mut relative = PathBuf::new();
                for _ in 0..levels {
                    relative.push("..");
                }
                Some(relative.join(tail))
            })
            .unwrap_or_else(|| path.clone());
        if let Ok(s) = serde_json::to_string(&relative) {
            data.push_str(&format!("Project={s}\r\n"));
        }
    }
}

pub(super) fn links(data: &str, project: &Path) -> Vec<PathBuf> {
    let folder = project.parent().unwrap_or(Path::new("."));
    let mut out = vec![];
    for path in data
        .lines()
        .skip_while(|s| s.trim() != "[TranslationMemory]")
        .skip(1)
        .take_while(|s| !s.trim_start().starts_with('['))
        .filter_map(|s| serde_json::from_str::<PathBuf>(s.strip_prefix("Project=")?).ok())
    {
        let mut path = path.as_path();
        let mut base = folder;
        while let (Ok(rest), Some(parent)) = (path.strip_prefix(".."), base.parent()) {
            base = parent;
            path = rest;
        }
        let path = base.join(path);
        if path != project
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("vssprj"))
            && !out.contains(&path)
        {
            out.push(path);
        }
    }
    out
}

// Never follow other projects' own TM links. No video, audio or scripts are loaded.
pub(super) fn load(path: &Path) -> Result<Vec<Entry>, String> {
    use crate::project_files::read_document as read;
    let data = read(path)?;
    let p = crate::project_files::Project::parse(path, &data)?;
    let mut rows = crate::web::parse(&p.subs, &read(&p.subs)?)
        .map_err(|e| format!("{} • {e}", p.subs.display()))?;
    for r in &mut rows {
        r.0 = r.0.checked_sub(p.tc).ok_or("TC")?;
        r.1 = r.1.checked_sub(p.tc).ok_or("TC")?;
    }
    crate::project_actors::restore(&data, &mut rows, p.tc);
    let offsets = crate::reference_delay::read(&data);
    let mut originals = [vec![], vec![]];
    for (i, file) in p.refs.iter().enumerate() {
        let Some(file) = file else { continue };
        let Some(text) = crate::project_files::read_link(file)? else { continue };
        let mut source = crate::web::parse(file, &text)
            .map_err(|e| format!("{} • {e}", file.display()))?;
        source.sort_by_key(|r| r.0);
        if offsets[i] != 0
            && !crate::reference_delay::Delay::default()
                .apply(&mut source, crate::reference_delay::Change::Set(offsets[i]))
        {
            return Err("TC".into());
        }
        originals[i] = source;
    }
    let mut entries = snapshot(&originals, &rows, p.tc);
    let name: Arc<str> = path.display().to_string().into();
    for entry in &mut entries {
        entry.project = name.clone();
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn word_and_number_changes() {
        let a = "Śnieg dziś -5 i -15 stopni.";
        let b = "Śnieg jutro - 5 i −20 stopni.";
        let [x, y] = changes(a, b);
        assert_eq!(
            x.into_iter().map(|r| &a[r]).collect::<Vec<_>>(),
            ["dziś", "-15"]
        );
        assert_eq!(
            y.into_iter().map(|r| &b[r]).collect::<Vec<_>>(),
            ["jutro", "−20"]
        );
        assert_eq!(episode("Example_Series_S5E05.rs"), "S5E05");
        assert_eq!(episode("Film"), "Film");
    }
    fn row(s: &str) -> Cue {
        Cue(0, 1000, s.into(), None)
    }
    #[test]
    fn cp1250_and_swapped_originals() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let project = root.join("S05E08.rs.vssprj");
        fs::write(&project,"[VisualSubsyncRS]\nSubtitlesFile=pl.srt\nSubtitlesVO_2=en.srt\n[SrtActors]\n0-1000-1=Jan\n").unwrap();
        let source = "1\n00:00:00,000 --> 00:00:01,000\n";
        for (file, text) in [
            ("pl.srt", "Zażółć gęślą jaźń"),
            ("en.srt", "<i>It's fine</i>"),
        ] {
            let value = format!("{source}{text}\n");
            let (bytes, _, _) = encoding_rs::WINDOWS_1250.encode(&value);
            fs::write(root.join(file), bytes).unwrap();
        }
        let entries = load(&project).unwrap();
        let hits = lookup(
            &[row("It’s fine")],
            &[row("")],
            0,
            0,
            Track(None),
            &entries,
            0,
        );
        assert_eq!(hits[0].text, "Zażółć gęślą jaźń");
        assert_eq!(hits[0].score, 100);
        assert_eq!(
            hits[0].context("local", false),
            "S05E08.rs · #1 · VO2 · Jan"
        );
    }

    #[test]
    fn accepting_a_match_suppresses_both_slots() {
        let source = [row("Are you there?")];
        let earlier = snapshot(&[source.to_vec(), vec![]], &[row("A")], 0);
        let other = snapshot(&[vec![row("Are you there!")], vec![]], &[row("B")], 0);
        let hits = [
            lookup(&source, &[row("")], 0, 0, Track(None), &other, 0),
            lookup(&source, &[row("")], 0, 0, Track(None), &earlier, 1),
        ];
        let (slot, hit) = automatic(&hits, "", None).unwrap();
        assert_eq!((slot, hit.text.as_str()), (1, "A"));
        assert_eq!(automatic(&hits, "", Some(0)).unwrap().1.text, "B");
        assert!(automatic(&hits, &hit.text, None).is_none());
        assert!(automatic(&hits, "A", Some(0)).is_none());
        assert!(automatic(&hits, "B", None).is_none());
    }

    #[test]
    fn ranking_counts_and_short_lines() {
        let mut source = vec![];
        let mut rows = vec![];
        for (i, (s, t, a)) in [
            ("Are you there?", "", "Ann"),
            ("Are you there?", "A", "Bob"),
            ("Are you there!", "A", "Bob"),
            ("Are you there?", "B", "Ann"),
        ]
        .into_iter()
        .enumerate()
        {
            let start = 1000 * i as u64;
            source.push(Cue(start, start + 900, s.into(), None));
            let mut cue = Cue(start, start + 900, t.into(), None);
            cue.ensure_actor().actor = a.into();
            rows.push(cue);
        }
        let hits = lookup(&source, &rows, 0, 0, Track(None), &[], 0);
        assert_eq!(hits[0].text, "B");
        assert_eq!(hits[1].count, 2);
        let entries = snapshot(&[vec![row("Tak.")], vec![row("Tak.")]], &[row("Yes.")], 0);
        let hits = lookup(&[row("Tak.")], &[row("")], 0, 0, Track(None), &entries, 0);
        assert_eq!(hits[0].count, 1);
        assert!(!hits[0].visible());
    }

    #[test]
    fn simultaneous_deliveries_are_isolated() {
        let mut sign = row("Znak");
        sign.ensure_actor().delivery = crate::srt::Delivery::ForcedOnly;
        let entries = snapshot(&[vec![row("Welcome")], vec![]], &[row("Dialog"), sign], 0);
        let mut current = row("");
        current.ensure_actor().delivery = crate::srt::Delivery::Both;
        for (forced, expected) in [(false, "Dialog"), (true, "Znak")] {
            let hits = lookup(
                &[row("Welcome")],
                std::slice::from_ref(&current),
                0,
                0,
                Track(Some(forced)),
                &entries,
                1,
            );
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].text, expected);
        }
    }

    #[test]
    fn discover_series() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let files = [
            "now.vssprj",
            "E01/a.vssprj",
            "E02/b.VSSPRJ",
            "Season/E03/b.vssprj",
            "old.vssprj.bak",
            "other.srt",
        ]
        .map(|s| root.join(s));
        for file in &files {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root, root.join("Season/loop")).unwrap();
        let (paths, errors) = discover(root, &files[..2]);
        assert!(errors.is_empty());
        assert_eq!(paths, files[2..4]);
        assert!(discover(root, &files).0.is_empty());
        assert!(!discover(&root.join("missing"), &[]).1.is_empty());
    }
    #[test]
    fn manual_links_and_subfolders() {
        let root = Path::new("series");
        let project = root.join("E3.vssprj");
        let a = root.join("A/episode.vssprj");
        let b = root.join("B/episode.vssprj");
        let mut data = String::new();
        append(
            &mut data,
            &project,
            &[a.clone(), b.clone(), project.clone(), a.clone()],
        );
        assert_eq!(links(&data, &project), vec![a, b]);
        assert!(links("", &project).is_empty());
    }
    #[test]
    fn moving_series_preserves_sibling_links() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Show");
        let a = root.join("E01");
        let b = root.join("E02");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let source = a.join("episode.vssprj");
        let project = b.join("episode.vssprj");
        fs::write(&source,"[VisualSubsyncRS]\nSubtitlesFile=pl.srt\nSubtitlesVO=en.srt\n[TranslationMemory]\nProject=\"missing.vssprj\"").unwrap();
        for (file, text) in [("pl.srt", "Cześć"), ("en.srt", "Hello")] {
            fs::write(
                a.join(file),
                format!("1\n00:00:00,000 --> 00:00:01,000\n{text}\n"),
            )
            .unwrap();
        }
        let mut data = String::new();
        append(&mut data, &project, &[source]);
        assert!(!data.contains("Show"));
        fs::write(project, &data).unwrap();
        let moved = temp.path().join("Moved");
        fs::rename(root, &moved).unwrap();
        let saved = moved.join("E02/episode.vssprj");
        let list = links(&fs::read_to_string(&saved).unwrap(), &saved);
        assert_eq!(list, [moved.join("E01/episode.vssprj")]);
        let entries = load(&list[0]).unwrap();
        let hits = lookup(&[row("Hello")], &[row("")], 0, 0, Track(None), &entries, 0);
        assert_eq!(hits[0].text, "Cześć");
    }
    #[test]
    fn exact_before_partial_and_swapped_tracks() {
        let source = [row("I will see you tomorrow.")];
        let rows = [row("")];
        let mut entries = snapshot(
            &[vec![row("I will see you tomorrow!")], vec![]],
            &[row("Jutro!")],
            0,
        );
        entries.extend(snapshot(&[source.to_vec(), vec![]], &[row("Jutro.")], 0));
        let hits = lookup(&source, &rows, 0, 0, Track(None), &entries, 0);
        assert_eq!(hits[0].score, 100);
        assert_eq!(hits[0].text, "Jutro.");
        assert!((70..100).contains(&hits[1].score));
        assert_eq!(
            lookup(&source, &rows, 0, 0, Track(None), &entries, 1)[0].score,
            100
        );
        assert!(lookup(&source, &rows, 0, 0, Track(Some(true)), &entries, 0).is_empty());
        assert_eq!(similarity(&grams("Yes"), &grams("No")), 0);
    }
}
