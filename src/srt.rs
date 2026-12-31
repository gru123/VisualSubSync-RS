#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Delivery {
    #[default]
    Regular,
    Both,
    ForcedOnly,
}
impl Delivery {
    pub fn includes(self, forced: bool) -> bool {
        matches!(self, Self::Both) || forced == matches!(self, Self::ForcedOnly)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cue(pub u64, pub u64, pub String, pub Option<crate::ass::Event>);
impl Cue {
    pub fn delivery(&self) -> Delivery {
        self.3.as_ref().map(|e| e.delivery).unwrap_or_default()
    }
    // A real ASS Dialogue always follows [Events] and Format, so line zero
    // distinguishes project-only speaker metadata from an ASS template.
    pub fn is_ass(&self) -> bool {
        self.3.as_ref().is_some_and(|e| e.line != 0)
    }
    pub fn ensure_actor(&mut self) -> &mut crate::ass::Event {
        self.3.get_or_insert_with(|| crate::ass::Event {
            line: 0,
            style: String::new(),
            actor: String::new(),
            voice: None,
            scene: false,
            delivery: Delivery::Regular,
        })
    }
}
pub fn stamp(t: u64) -> String {
    format!(
        "{:02}:{:02}:{:02},{:03}",
        t / 3600000,
        t / 60000 % 60,
        t / 1000 % 60,
        t % 1000
    )
}
pub fn time(s: &str) -> Option<u64> {
    let parts = s.trim().split([':', ',', '.']).collect::<Vec<_>>();
    let [h, m, s, f] = parts.as_slice() else {
        return None;
    };
    if f.len() != 3 || parts.iter().any(|a| !a.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let [h, m, s, f] = [h, m, s, f].map(|a| a.parse::<u64>().unwrap_or(u64::MAX));
    if h > 9999 || m >= 60 || s >= 60 || f >= 1000 {
        return None;
    }
    Some(((h * 60 + m) * 60 + s) * 1000 + f)
}
pub fn parse(input: &str) -> Result<Vec<Cue>, String> {
    let mut out = vec![];
    let input = input.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut lines = input.lines().peekable();
    while let Some(mut line) = lines.next() {
        if line.trim().is_empty() {
            continue;
        }
        let error = || format!("Invalid subtitle number {}", out.len() + 1);
        if line.trim().parse::<usize>().is_ok() {
            line = lines.next().ok_or_else(error)?
        }
        let (a, b) = line.split_once("-->").ok_or_else(error)?;
        let a = time(a).ok_or_else(error)?;
        let b = time(b).ok_or_else(error)?;
        let body = lines
            .by_ref()
            .take_while(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if b <= a {
            return Err(error());
        }
        out.push(Cue(a, b, body, None))
    }
    if out.is_empty() && !input.trim().is_empty() {
        return Err("Empty file".into());
    }
    Ok(out)
}
pub fn encode(rows: &[Cue]) -> String {
    rows.iter()
        .enumerate()
        .map(|(i, Cue(a, b, t, _))| {
            format!(
                "{}\r\n{} --> {}\r\n{}\r\n\r\n",
                i + 1,
                stamp(*a),
                stamp(*b),
                t.replace('\n', "\r\n")
            )
        })
        .collect()
}
#[test]
fn roundtrip() {
    let data = vec![
        Cue(1, 3700001, "Zażółć\ngęślą".into(), None),
        Cue(3800000, 3900000, "Hej".into(), None),
    ];
    assert_eq!(parse(&format!("\u{feff}{}", encode(&data))).unwrap(), data)
}
#[test]
fn invalid() {
    assert!(parse("1\n00:00:02,000 --> 00:00:01,000\nHej").is_err());
    assert!(time("00:60:00,000").is_none());
    assert!(parse(&encode(&[])).unwrap().is_empty())
}

#[test]
fn empty_cue_between_lines() {
    let rows=parse("269\r\n00:00:01,000 --> 00:00:02,000\r\nA\r\n\r\n270\r\n00:00:03,000 --> 00:00:03,092\r\n\r\n\r\n271\r\n00:00:04,000 --> 00:00:05,000\r\nB").unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1], Cue(3000, 3092, String::new(), None));
    assert_eq!(rows[2].2, "B");
    assert_eq!(parse(&encode(&rows)).unwrap(), rows);
    let mut full: Vec<Cue> = (1..=271)
        .map(|i| Cue(i * 1000, i * 1000 + 92, format!("Test {i}"), None))
        .collect();
    full[269].2.clear();
    assert_eq!(parse(&encode(&full)).unwrap(), full);
}
