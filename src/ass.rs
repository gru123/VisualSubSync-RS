//! Keep the original file as a template. A cue points at its Dialogue line,
//! so editing or undoing an edit never discards style, effect or margin fields.
use crate::srt::Cue;

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub line: usize,
    pub actor: String,
    pub style: String,
    pub scene: bool,
    pub delivery: crate::srt::Delivery,
    // Session-only provenance, copied with the cue into undo history.
    pub voice: Option<(u64, String, String)>,
}

#[derive(Debug)]
pub struct Ass {
    lines: Vec<String>,
    format: Vec<String>,
    start: usize,
    end: usize,
    name: usize,
    first: usize,
    last: usize,
    bom: bool,
}

fn time(input: &str) -> Option<u64> {
    let (h, rest) = input.trim().split_once(':')?;
    let (m, rest) = rest.split_once(':')?;
    let (s, f) = rest.split_once('.')?;
    if f.len() != 2 {
        return None;
    }
    crate::srt::time(&format!("{h}:{m}:{s},{f}0"))
}
fn stamp(cs: u64) -> String {
    format!(
        "{}:{:02}:{:02}.{:02}",
        cs / 360000,
        cs / 6000 % 60,
        cs / 100 % 60,
        cs % 100
    )
}
fn fields(line: &str, count: usize) -> Vec<String> {
    line.split_once(':')
        .unwrap()
        .1
        .trim_start()
        .splitn(count, ',')
        .map(str::to_owned)
        .collect()
}
const SCENE: &str = "VSS:scene";
const COMMENT: &str = "{VSS:scene}";
impl Ass {
    pub fn parse(input: &str) -> Result<(Self, Vec<Cue>), String> {
        let mut insert = 0;
        let mut lines: Vec<_> = input
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::to_owned)
            .collect();
        let mut events = false;
        let mut fmt = Vec::<String>::new();
        let mut rows = vec![];
        let mut indices = None;
        for (i, line) in lines.iter().enumerate() {
            let line = line.trim_start();
            if line.starts_with('[') {
                events = line.trim().eq_ignore_ascii_case("[events]");
                continue;
            }
            if !events {
                continue;
            }
            let Some((kind, value)) = line.split_once(':') else {
                continue;
            };
            if kind.trim().eq_ignore_ascii_case("Format") {
                insert = i + 1;
                let next: Vec<_> = value
                    .split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .collect();
                if !fmt.is_empty() && next != fmt {
                    return Err("Multiple event formats in one ASS file".into());
                }
                fmt = next;
                if !fmt.last().is_some_and(|s| s == "text") {
                    return Err("Text must be the last field in the ASS event format".into());
                }
                let col = |key: &str| {
                    fmt.iter()
                        .position(|v| v == key)
                        .ok_or_else(|| format!("Missing ASS field {key}"))
                };
                indices = Some((
                    col("start")?,
                    col("end")?,
                    col("name").or_else(|_| col("actor"))?,
                ));
            } else if kind.trim().eq_ignore_ascii_case("Dialogue") {
                let (a, b, n) = indices.ok_or("Missing Format before Dialogue")?;
                let parts = fields(line, fmt.len());
                let invalid = || format!("Invalid ASS Dialogue entry on line {}", i + 1);
                if parts.len() != fmt.len() {
                    return Err(invalid());
                }
                let start = time(&parts[a]).ok_or_else(invalid)?;
                let end = time(&parts[b]).ok_or_else(invalid)?;
                if end <= start {
                    return Err(invalid());
                }
                let raw = parts.last().unwrap();
                let marked = fmt
                    .iter()
                    .position(|k| k == "effect")
                    .is_some_and(|j| parts[j] == SCENE);
                rows.push(Cue(
                    start,
                    end,
                    raw.strip_prefix(COMMENT)
                        .unwrap_or(raw)
                        .replace("\\N", "\n"),
                    Some(Event {
                        line: i,
                        actor: parts[n].clone(),
                        style: fmt
                            .iter()
                            .position(|k| k == "style")
                            .map(|j| parts[j].trim().to_owned())
                            .unwrap_or_default(),
                        voice: None,
                        delivery: Default::default(),
                        scene: marked || raw.starts_with(COMMENT),
                    }),
                ));
            }
        }
        let (start, end, name) = indices.ok_or("Missing ASS Events section")?;
        let (first, last) = if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
            (
                first.3.as_ref().unwrap().line,
                last.3.as_ref().unwrap().line,
            )
        } else {
            // Keep a field template for later insertions. encode emits only actual cues.
            let parts = fmt
                .iter()
                .map(|k| match k.as_str() {
                    "style" => "Default",
                    "layer" | "marginl" | "marginr" | "marginv" => "0",
                    _ => "",
                })
                .collect::<Vec<_>>();
            lines.insert(insert, format!("Dialogue: {}", parts.join(",")));
            (insert, insert)
        };
        Ok((
            Self {
                lines,
                format: fmt,
                start,
                end,
                name,
                first,
                last,
                bom: input.starts_with('\u{feff}'),
            },
            rows,
        ))
    }
    pub fn adopt(&self, rows: &mut [Cue]) {
        for row in rows {
            let mut event = self.blank_event();
            if let Some(old) = row.3.take() {
                event.actor = old.actor.replace(',', "，");
                event.voice = old.voice;
                event.scene = old.scene;
                event.delivery = old.delivery;
            }
            row.3 = Some(event);
            for tag in ["i", "b", "u", "s"] {
                row.2 = row
                    .2
                    .replace(&format!("<{tag}>"), &format!(r"{{\{tag}1}}"))
                    .replace(&format!("</{tag}>"), &format!(r"{{\{tag}0}}"));
            }
        }
    }
    pub fn blank_event(&self) -> Event {
        let parts = fields(&self.lines[self.first], self.format.len());
        let style = self
            .format
            .iter()
            .position(|k| k == "style")
            .map(|j| parts[j].trim().to_owned())
            .unwrap_or_default();
        Event {
            line: self.first,
            actor: String::new(),
            style,
            voice: None,
            scene: false,
            delivery: Default::default(),
        }
    }
    pub fn encode(&self, rows: &[Cue]) -> String {
        let mut output = self.lines[..self.first].to_vec();
        let mut cues = rows.iter().peekable();
        for i in self.first..=self.last {
            let line = &self.lines[i];
            if !line
                .split_once(':')
                .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("Dialogue"))
            {
                output.push(line.clone());
                continue;
            }
            while cues
                .peek()
                .is_some_and(|cue| cue.3.as_ref().unwrap().line <= i)
            {
                let Cue(a, b, text, event) = cues.next().unwrap();
                // Reordered cues still own their original style, margins and effects.
                let template = &self.lines[event.as_ref().unwrap().line];
                let mut parts = fields(template, self.format.len());
                let start = (a + 5) / 10;
                parts[self.start] = stamp(start);
                parts[self.end] = stamp(((b + 5) / 10).max(start + 1));
                parts[self.name] = event.as_ref().unwrap().actor.clone();
                let mut prefix = "";
                let scene = event.as_ref().unwrap().scene;
                match self.format.iter().position(|s| s == "effect") {
                    Some(j) if parts[j].is_empty() || parts[j] == SCENE => {
                        parts[j] = if scene { SCENE.into() } else { String::new() }
                    }
                    _ if scene => prefix = COMMENT,
                    _ => {}
                }
                *parts.last_mut().unwrap() = prefix.to_owned() + &text.replace('\n', "\\N");
                output.push(format!("Dialogue: {}", parts.join(",")));
            }
        }
        output.extend_from_slice(&self.lines[self.last + 1..]);
        format!(
            "{}{}\r\n",
            if self.bom { "\u{feff}" } else { "" },
            output.join("\r\n")
        )
    }
}

#[test]
fn empty_ass_round_trip() {
    let (doc, _) = Ass::parse(include_str!("../speakers/default.ass")).unwrap();
    let empty = doc.encode(&[]);
    assert!(!empty.contains("Dialogue:"));
    let (doc, rows) = Ass::parse(&empty).unwrap();
    assert!(rows.is_empty());
    let saved = doc.encode(&[Cue(0, 2000, "Test".into(), Some(doc.blank_event()))]);
    let (_, rows) = Ass::parse(&saved).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].2, "Test");
}
#[test]
fn keep_styles_and_actor() {
    let input = "[Script Info]\nTitle: Example\n[V4+ Styles]\nStyle: Test,Arial\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 1,0:00:01.00,0:00:03.50,Test,A,0,1,2,,{\\i1}A, B\\NC\nComment: existing\nDialogue: 2,0:00:04.00,0:00:05.00,Test,B,0,0,0,,D";
    let (doc, mut rows) = Ass::parse(input).unwrap();
    assert_eq!(rows[0].2, "{\\i1}A, B\nC");
    assert_eq!(rows[0].3.as_ref().unwrap().style, "Test");
    rows[0].3.as_mut().unwrap().actor = "Żaneta".into();
    let mut extra = rows[0].clone();
    extra.2 = "Extra".into();
    rows.insert(1, extra);
    rows.pop();
    let output = doc.encode(&rows);
    assert!(output.contains("Style: Test,Arial") && output.contains("Comment: existing"));
    assert!(output.contains("Test,Żaneta,0,1,2,,{\\i1}A, B\\NC"));
    let (_, again) = Ass::parse(&output).unwrap();
    assert_eq!(again.len(), 2);
    assert_eq!(again[1].2, "Extra");
}

#[test]
fn scene_roundtrip_preserves_effects() {
    for effect in ["", "Banner;10;0;20"] {
        let src = format!(
            "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.00,Default,Ania,0,0,0,{effect},{{\\i1}}Witaj, świecie!"
        );
        let (ass, mut rows) = Ass::parse(&src).unwrap();
        let original = ass.encode(&rows);
        rows[0].3.as_mut().unwrap().scene = true;
        let marked = ass.encode(&rows);
        assert!(marked.contains(if effect.is_empty() {
            ",VSS:scene,"
        } else {
            ",Banner;10;0;20,{VSS:scene}"
        }));
        let (ass, mut reopened) = Ass::parse(&marked).unwrap();
        assert_eq!(rows, reopened);
        reopened[0].3.as_mut().unwrap().scene = false;
        assert_eq!(ass.encode(&reopened), original);
    }
}

#[test]
fn export_new_ass() {
    let (doc, _) = Ass::parse(include_str!("../speakers/default.ass")).unwrap();
    let mut rows = vec![Cue(1000, 2500, "<i>Hej</i>\nTak".into(), None)];
    rows[0].ensure_actor().actor = "KEN".into();
    doc.adopt(&mut rows);
    let (_, saved) = Ass::parse(&doc.encode(&rows)).unwrap();
    assert_eq!(saved, rows);
    assert_eq!(saved[0].2, "{\\i1}Hej{\\i0}\nTak");
    assert_eq!(saved[0].3.as_ref().unwrap().actor, "KEN");
}

#[test]
fn reordered_dialogues_keep_templates() {
    let source = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:02.00,0:00:03.00,Default,A,0,0,0,,First\nComment: existing\nDialogue: 1,0:00:00.00,0:00:01.00,Sign,B,1,2,3,,Second";
    let (doc, mut rows) = Ass::parse(source).unwrap();
    rows.sort_by_key(|r| r.0);
    let output = doc.encode(&rows);
    assert!(output.contains("Comment: existing"));
    assert!(output.contains("Sign,B,1,2,3,,Second"));
    let (_, saved) = Ass::parse(&output).unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].2, "Second");
    assert_eq!(saved[1].2, "First");
}
