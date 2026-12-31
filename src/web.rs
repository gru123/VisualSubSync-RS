//! Text subtitle interchange. ASS templates and SRT project metadata stay separate.
use crate::srt::{self, Cue};
use roxmltree::Node;
use std::{collections::BTreeMap, path::Path};

pub const WEB: &[&str] = &["vtt", "webvtt", "ttml", "dfxp", "imsc", "xml"];
pub const ALL: &[&str] = &["srt", "ass", "vtt", "webvtt", "ttml", "dfxp", "imsc", "xml"];
pub fn extension(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?;
    ALL.iter().copied().find(|e| ext.eq_ignore_ascii_case(e))
}
fn vtt(ext: &str) -> bool {
    matches!(ext, "vtt" | "webvtt")
}
pub fn parse(path: &Path, source: &str) -> Result<Vec<Cue>, String> {
    let data = source.trim_start_matches('\u{feff}');
    match extension(path) {
        Some("ass") => crate::ass::Ass::parse(data).map(|p| p.1),
        Some("srt") | None => srt::parse(data),
        Some(e) if vtt(e) => read_vtt(data),
        _ => read_xml(data),
    }
}
fn stamp(t: u64) -> String {
    srt::stamp(t).replace(',', ".")
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn decode(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", "\u{a0}")
        .replace("&lrm;", "\u{200e}")
        .replace("&rlm;", "\u{200f}")
        .replace("&amp;", "&")
}
fn actor(row: &Cue) -> &str {
    row.3.as_ref().map_or("", |e| e.actor.trim())
}
fn vtime(s: &str) -> Option<u64> {
    if s.matches(':').count() == 1 {
        srt::time(&format!("00:{s}"))
    } else {
        srt::time(s)
    }
}
fn read_vtt(data: &str) -> Result<Vec<Cue>, String> {
    let normalized = data.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<_> = normalized.lines().collect();
    let mut blocks = lines
        .split(|s| s.trim().is_empty())
        .filter(|b| !b.is_empty());
    let head = blocks.next().ok_or("WEBVTT")?;
    if head[0].split_whitespace().next() != Some("WEBVTT") || head.iter().any(|l| l.contains("-->"))
    {
        return Err("Missing WEBVTT header".into());
    }
    let mut rows = vec![];
    for block in blocks {
        if matches!(
            block[0].split_whitespace().next(),
            Some("NOTE" | "STYLE" | "REGION")
        ) {
            continue;
        }
        let i = usize::from(!block[0].contains("-->"));
        let invalid = || format!("WebVTT • {}", block[0]);
        let (start, end) = block
            .get(i)
            .and_then(|s| s.split_once("-->"))
            .ok_or_else(invalid)?;
        let a = vtime(start.trim()).ok_or_else(invalid)?;
        let mut fields = end.split_whitespace();
        let b = fields
            .next()
            .and_then(vtime)
            .filter(|b| *b > a)
            .ok_or_else(invalid)?;
        let text = block[i + 1..].join("\n");
        let mut row = Cue(a, b, text, None);
        let meta = row.ensure_actor();
        meta.style = fields.collect::<Vec<_>>().join(" ");
        if let Some((tag, body)) = row.2.strip_prefix("<v ").and_then(|s| s.split_once('>')) {
            if !body.contains("<v ") && (!body.contains("</v>") || body.ends_with("</v>")) {
                row.3.as_mut().unwrap().actor = decode(tag.trim());
                row.2 = body.strip_suffix("</v>").unwrap_or(body).to_string();
            }
        }
        row.2 = decode(&row.2);
        rows.push(row);
    }
    Ok(rows)
}
fn inline(text: &str, xml: bool) -> String {
    let mut s = escape(text);
    for (tag, prop) in [
        ("i", "fontStyle=\"italic\""),
        ("b", "fontWeight=\"bold\""),
        ("u", "textDecoration=\"underline\""),
    ] {
        let open = if xml {
            format!("<span tts:{prop}>")
        } else {
            format!("<{tag}>")
        };
        let close = if xml {
            "</span>".into()
        } else {
            format!("</{tag}>")
        };
        s = s
            .replace(&format!("&lt;{tag}&gt;"), &open)
            .replace(&format!("&lt;/{tag}&gt;"), &close);
    }
    if xml {
        return s.replace('\n', "<br/>");
    }
    // Retain WebVTT classes, inline timestamps, ruby and multiple speaker runs.
    let mut out = String::new();
    let mut pending = s.as_str();
    while let Some((before, tail)) = pending.split_once("&lt;") {
        out.push_str(before);
        let Some((tag, rest)) = tail.split_once("&gt;") else {
            out.push_str("&lt;");
            out.push_str(tail);
            return out;
        };
        let name = tag
            .trim_start_matches('/')
            .split([' ', '.'])
            .next()
            .unwrap_or("");
        if matches!(name, "v" | "lang" | "ruby" | "rt" | "c") || vtime(tag).is_some() {
            out.push_str(&format!("<{tag}>"))
        } else {
            out.push_str(&format!("&lt;{tag}&gt;"))
        }
        pending = rest;
    }
    out + pending
}
fn write_vtt(rows: &[Cue]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for r in rows {
        let mut text = inline(&r.2, false);
        if !actor(r).is_empty() {
            text = format!("<v {}>{text}</v>", escape(actor(r)))
        }
        let settings = r.3.as_ref().map_or("", |e| e.style.as_str());
        out.push_str(&format!(
            "{} --> {}{}{}\n{text}\n\n",
            stamp(r.0),
            stamp(r.1),
            if settings.is_empty() { "" } else { " " },
            settings
        ));
    }
    out
}

fn attr<'a, 'b>(n: Node<'a, 'b>, key: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == key).map(|a| a.value())
}
struct Clock {
    fps: f64,
    tick: f64,
    sub: f64,
}
impl Clock {
    fn read(root: Node) -> Option<Self> {
        let rate = attr(root, "frameRate")
            .unwrap_or("30")
            .parse::<f64>()
            .ok()?;
        let mut ratio = attr(root, "frameRateMultiplier")
            .unwrap_or("1 1")
            .split_whitespace();
        let fps = rate * ratio.next()?.parse::<f64>().ok()? / ratio.next()?.parse::<f64>().ok()?;
        let sub = attr(root, "subFrameRate")
            .unwrap_or("1")
            .parse::<f64>()
            .ok()?;
        let tick = match attr(root, "tickRate") {
            Some(s) => s.parse().ok()?,
            None if attr(root, "frameRate").is_some() => fps * sub,
            None => 1.,
        };
        [fps, tick, sub]
            .iter()
            .all(|v| v.is_finite() && *v > 0.)
            .then_some(Self { fps, tick, sub })
    }
    fn time(&self, s: &str) -> Option<u64> {
        let num = |s: &str| s.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.);
        let s = s.trim();
        let seconds = if s.contains(':') {
            let mut parts = s.split(':');
            let h = num(parts.next()?)?;
            let m = num(parts.next()?)?;
            let sec = num(parts.next()?)?;
            if m >= 60. || sec >= 60. {
                return None;
            }
            let frames = if let Some(f) = parts.next() {
                let (f, sub) = f.split_once('.').unwrap_or((f, "0"));
                (num(f)? + num(sub)? / self.sub) / self.fps
            } else {
                0.
            };
            if parts.next().is_some() {
                return None;
            }
            h * 3600. + m * 60. + sec + frames
        } else {
            let (v, unit) = [
                ("ms", 0.001),
                ("s", 1.),
                ("m", 60.),
                ("h", 3600.),
                ("f", 1. / self.fps),
                ("t", 1. / self.tick),
            ]
            .into_iter()
            .find_map(|(u, k)| Some((num(s.strip_suffix(u)?)?, k)))?;
            v * unit
        };
        (seconds < 36_000_000.).then_some((seconds * 1000.).round() as u64)
    }
}
fn content(n: Node, out: &mut String, preserve: bool) {
    if n.is_text() {
        let s = n.text().unwrap_or("");
        if preserve {
            out.push_str(s)
        } else {
            for c in s.chars() {
                if matches!(c, ' ' | '\t' | '\r' | '\n') {
                    if !out.is_empty() && !out.ends_with([' ', '\n']) {
                        out.push(' ')
                    }
                } else {
                    out.push(c)
                }
            }
        }
        return;
    }
    if !n.is_element() || matches!(n.tag_name().name(), "metadata" | "set") {
        return;
    }
    if n.tag_name().name() == "br" {
        if !preserve && out.ends_with(' ') {
            out.pop();
        }
        out.push('\n');
        return;
    }
    let styles = [
        ("fontStyle", "italic", "i"),
        ("fontWeight", "bold", "b"),
        ("textDecoration", "underline", "u"),
    ];
    for (k, v, t) in styles {
        if attr(n, k) == Some(v) {
            out.push_str(&format!("<{t}>"))
        }
    }
    let preserve = attr(n, "space").map_or(preserve, |s| s == "preserve");
    for child in n.children() {
        content(child, out, preserve)
    }
    for (k, v, t) in styles.into_iter().rev() {
        if attr(n, k) == Some(v) {
            out.push_str(&format!("</{t}>"))
        }
    }
}
const IMSC_STYLE: &str = "http://www.w3.org/ns/ttml/profile/imsc1#styling";

type Styles<'a, 'b> = BTreeMap<&'a str, Node<'a, 'b>>;

// Inline properties override style references. Later references take precedence.
fn forced_style<'a, 'b>(
    n: Node<'a, 'b>,
    styles: &Styles<'a, 'b>,
    cache: &mut BTreeMap<&'a str, Option<bool>>,
    depth: usize,
) -> Result<Option<bool>, String> {
    if depth > 64 {
        return Err("TTML • cyclic or excessive style nesting".into());
    }
    match n.attribute((IMSC_STYLE, "forcedDisplay")) {
        Some("true") => return Ok(Some(true)),
        Some("false") => return Ok(Some(false)),
        Some(_) => return Err("TTML • invalid forcedDisplay".into()),
        None => {}
    }
    for id in n
        .attribute("style")
        .unwrap_or_default()
        .split_whitespace()
        .rev()
    {
        let Some(&style) = styles.get(id) else {
            continue;
        };
        if !cache.contains_key(id) {
            let value = forced_style(style, styles, cache, depth + 1)?;
            cache.insert(id, value);
        }
        if let Some(value) = cache[id] {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

fn read_xml(data: &str) -> Result<Vec<Cue>, String> {
    let doc = roxmltree::Document::parse(data).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    if root.tag_name().name() != "tt" {
        return Err("TTML • missing <tt>".into());
    }
    if doc.descendants().any(|n| {
        attr(n, "timeContainer") == Some("seq")
            || attr(n, "backgroundImage").is_some()
            || n.tag_name().name() == "image"
    }) {
        return Err("TTML • images or timeContainer=seq are unsupported".into());
    }
    let clock = Clock::read(root).ok_or("TTML • frameRate")?;
    let mut names = BTreeMap::new();
    for agent in doc.descendants().filter(|n| n.tag_name().name() == "agent") {
        if let Some(id) = attr(agent, "id") {
            if let Some(name) = agent
                .children()
                .find(|n| n.tag_name().name() == "name")
                .and_then(|n| n.text())
            {
                names.insert(id, name);
            }
        }
    }
    let mut styles = Styles::new();
    let mut regions = Styles::new();
    let mut cache = BTreeMap::new();
    for n in doc.descendants().filter(Node::is_element) {
        if let Some(id) = attr(n, "id") {
            match n.tag_name().name() {
                "style" => {
                    styles.insert(id, n);
                }
                "region" => {
                    regions.insert(id, n);
                }
                _ => {}
            }
        }
    }
    let mut rows = vec![];
    for p in doc.descendants().filter(|n| n.tag_name().name() == "p") {
        let mut start = 0u64;
        let mut end = 36_000_000_000u64;
        let mut speaker = None;
        let mut preserve = false;
        for n in p.ancestors().collect::<Vec<_>>().into_iter().rev() {
            let time = |v: &str| clock.time(v).ok_or_else(|| format!("TTML • {v}"));
            let base = start;
            if let Some(v) = attr(n, "begin") {
                start += time(v)?
            }
            if let Some(v) = attr(n, "end") {
                end = end.min(base + time(v)?)
            }
            if let Some(v) = attr(n, "dur") {
                end = end.min(start + time(v)?)
            }
            speaker = attr(n, "agent").or(speaker);
            preserve = attr(n, "space").map_or(preserve, |v| v == "preserve");
        }
        if end <= start || end >= 36_000_000_000 {
            return Err(format!(
                "TTML • invalid timing for subtitle {}",
                rows.len() + 1
            ));
        }
        let mut text = String::new();
        content(p, &mut text, preserve);
        if !preserve {
            text = text.trim().to_owned()
        }
        let mut r = Cue(start, end, text, None);
        let mut forced = None;
        for text in p
            .descendants()
            .filter(|n| n.is_text() && n.text().is_some_and(|t| !t.trim().is_empty()))
        {
            let mut value = None;
            let mut region = None;
            for n in text.ancestors().filter(Node::is_element) {
                region = region.or_else(|| n.attribute("region"));
                value = forced_style(n, &styles, &mut cache, 0)?;
                if value.is_some() {
                    break;
                }
            }
            if value.is_none()
                && let Some(&n) = region.and_then(|id| regions.get(id))
            {
                value = forced_style(n, &styles, &mut cache, 0)?;
            }
            let value = value.unwrap_or(false);
            if forced.replace(value).is_some_and(|old| old != value) {
                return Err(format!(
                    "TTML • mixed forced and regular text in subtitle {}",
                    rows.len() + 1
                ));
            }
        }
        if forced == Some(true) {
            r.ensure_actor().delivery = srt::Delivery::Both;
        }
        if let Some(id) = speaker.or_else(|| p.descendants().find_map(|n| attr(n, "agent"))) {
            r.ensure_actor().actor = id
                .split_whitespace()
                .map(|s| {
                    let s = s.trim_start_matches('#');
                    names.get(s).copied().unwrap_or(s)
                })
                .collect::<Vec<_>>()
                .join(" / ");
        }
        rows.push(r)
    }
    Ok(rows)
}
fn write_xml(rows: &[Cue], imsc: bool) -> Result<String, String> {
    let profile = if imsc {
        " ttp:profile=\"http://www.w3.org/ns/ttml/profile/imsc1/text\""
    } else {
        ""
    };
    let mut out = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:itts="{IMSC_STYLE}" xml:lang="und" ttp:timeBase="media"{profile}>
"#
    );
    let mut ids = BTreeMap::new();
    for r in rows {
        if !actor(r).is_empty() {
            let i = ids.len() + 1;
            ids.entry(actor(r)).or_insert(i);
        }
    }
    if !ids.is_empty() {
        out.push_str("<head><metadata>\n");
        for (name, id) in &ids {
            out.push_str(&format!(
                "<ttm:agent xml:id=\"a{id}\" type=\"person\"><ttm:name>{}</ttm:name></ttm:agent>\n",
                escape(name)
            ))
        }
        out.push_str("</metadata></head>\n");
    }
    out.push_str("<body><div>\n");
    for r in rows {
        let forced = if r.delivery().includes(true) {
            r#" itts:forcedDisplay="true""#
        } else {
            ""
        };
        let agent = ids
            .get(actor(r))
            .map_or(String::new(), |i| format!(" ttm:agent=\"a{i}\""));
        out.push_str(&format!(
            "<p begin=\"{}\" end=\"{}\" xml:space=\"preserve\"{agent}{forced}>{}</p>\n",
            stamp(r.0),
            stamp(r.1),
            inline(&r.2, true)
        ))
    }
    out.push_str("</div></body></tt>\n");
    roxmltree::Document::parse(&out).map_err(|e| e.to_string())?;
    Ok(out)
}
pub fn encode(ext: &str, rows: &[Cue]) -> Result<String, String> {
    if vtt(ext) {
        if rows
            .iter()
            .any(|r| r.2.trim_end().lines().any(|line| line.trim().is_empty()))
        {
            return Err("WebVTT • empty line in subtitle".into());
        }
        Ok(write_vtt(rows))
    } else if WEB.contains(&ext) {
        write_xml(rows, ext == "imsc")
    } else {
        Ok(srt::encode(rows))
    }
}

// Refuse to overwrite source-only layout, timing or metadata that the editor
// cannot represent. Saving a normalized copy under a different name is safe.
pub fn rich(ext: &str, data: &str) -> bool {
    let data = data.trim_start_matches('\u{feff}');
    if data.trim().is_empty() {
        return false;
    }
    if vtt(ext) {
        let normalized = data.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines = normalized.lines();
        if lines.next() != Some("WEBVTT") {
            return true;
        }
        let mut start = true;
        for line in lines {
            if line.trim().is_empty() {
                start = true;
                continue;
            }
            if start && !line.contains("-->") {
                return true;
            }
            start = false;
        }
        return false;
    }
    let Ok(doc) = roxmltree::Document::parse(data) else {
        return true;
    };
    doc.descendants().any(|n| {
        if n.is_comment() || n.is_pi() {
            return true;
        }
        if !n.is_element() {
            return false;
        }
        let tag = n.tag_name().name();
        if !matches!(
            tag,
            "tt" | "head" | "metadata" | "agent" | "name" | "body" | "div" | "p" | "br" | "span"
        ) {
            return true;
        }
        n.attributes().any(|a| match (tag, a.name()) {
            ("p", "forcedDisplay") => a.namespace() != Some(IMSC_STYLE) || a.value() != "true",
            ("tt", "lang") => a.value() != "und",
            ("tt", "profile") => {
                ext != "imsc" || a.value() != "http://www.w3.org/ns/ttml/profile/imsc1/text"
            }
            ("tt", "timeBase") => a.value() != "media",
            ("agent", "id" | "type") | ("p", "space" | "agent" | "begin" | "end" | "dur") => false,
            ("span", "fontWeight") => a.value() != "bold",
            ("span", "fontStyle") => a.value() != "italic",
            ("span", "textDecoration") => a.value() != "underline",
            _ => true,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forced_narratives() {
        let input = format!(
            r#"<tt xmlns:f="{IMSC_STYLE}"><head>
            <style xml:id="sign" f:forcedDisplay="true"/><style xml:id="derived" style="sign"/>
            <region xml:id="top" style="derived"/></head>
            <body><div region="top"><p dur="2s">Sign</p>
            <p dur="2s" f:forcedDisplay="false">Voice</p>
            <p dur="2s"><span style="sign">Other</span></p></div></body></tt>"#
        );
        let rows = read_xml(&input).unwrap();
        use srt::Delivery::*;
        assert_eq!(
            rows.iter().map(Cue::delivery).collect::<Vec<_>>(),
            [Both, Regular, Both]
        );
        for imsc in [true, false] {
            let out = write_xml(&rows, imsc).unwrap();
            assert!(!rich(if imsc { "imsc" } else { "ttml" }, &out));
            assert_eq!(read_xml(&out).unwrap(), rows);
        }
        assert!(
            read_xml(&input.replace("Voice", r#"Voice<span style="sign">Sign</span>"#)).is_err()
        );
        assert!(read_xml(&input.replace("style=\"sign\"", "style=\"derived\"")).is_err());
    }
    #[test]
    fn webvtt() {
        let input = "\u{feff}WEBVTT\r\n\r\nNOTE test\r\n\r\ncue1\r\n00:01.020 --> 00:03.450 line:10% align:start\r\n<v Łukasz &amp; Ola><i>A</i>\r\nB &amp; C</v>\r\n";
        let rows = parse(Path::new("x.VTT"), input).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].0, rows[0].1), (1020, 3450));
        assert_eq!(actor(&rows[0]), "Łukasz & Ola");
        assert_eq!(rows[0].2, "<i>A</i>\nB & C");
        assert!(rich("vtt", input));
        let out = encode("vtt", &rows).unwrap();
        assert!(!rich("vtt", &out));
        assert_eq!(read_vtt(&out).unwrap(), rows);
    }
    #[test]
    fn xml_clock() {
        let data = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:p="http://www.w3.org/ns/ttml#parameter" xmlns:m="http://www.w3.org/ns/ttml#metadata" p:frameRate="25" p:tickRate="100"><head><metadata><m:agent xml:id="a"><m:name>Żaneta</m:name></m:agent></metadata></head><body begin="1s"><div><p begin="00:00:01:12" dur="150t" m:agent="a">A &amp; B<br/> Druga</p><p begin="3s" end="4500ms">Test</p></div></body></tt>"#;
        let rows = read_xml(data).unwrap();
        assert_eq!((rows[0].0, rows[0].1), (2480, 3980));
        assert_eq!(actor(&rows[0]), "Żaneta");
        assert_eq!(rows[0].2, "A & B\nDruga");
        assert_eq!((rows[1].0, rows[1].1), (4000, 5500));
        assert!(rich("ttml", data));
    }
    #[test]
    fn interchange() {
        for ext in WEB {
            let mut row = Cue(490, 1999, "<i>Łódź</i> & <b>Wiedeń</b>\n2 < 3".into(), None);
            row.ensure_actor().actor = "Jan & Anna".into();
            let rows = vec![row];
            let text = encode(ext, &rows).unwrap();
            assert!(!rich(ext, &text), "{ext}");
            assert_eq!(parse(Path::new(&format!("x.{ext}")), &text).unwrap(), rows);
        }
    }
    #[test]
    fn errors() {
        assert!(read_xml("<tt><body><p begin='2s' end='1s'>x</p></body></tt>").is_err());
        assert!(read_xml("<tt><body><image/></body></tt>").is_err());
        assert!(read_vtt("WEBVTT\n\n00:10.000 --> 00:02.000\nx").is_err());
        assert!(read_xml("<other/>").is_err());
    }
}
