use std::path::PathBuf;

pub fn remember(paths: &mut Vec<PathBuf>, path: PathBuf) {
    paths.retain(|p| p != &path);
    paths.insert(0, path);
    paths.truncate(8)
}

pub fn decode(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.starts_with(&[255, 254]) {
        return Ok(String::from_utf16_lossy(
            &bytes[2..]
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect::<Vec<_>>(),
        ));
    }
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

// Use the same decoder for standalone subtitles, originals and linked projects.
pub fn read_document(path: &std::path::Path) -> Result<String, String> {
    read_with_encoding(path, None)
}

// Only an absent linked file is optional. Report permission and decoding errors.
pub fn read_link(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read(path) {
        Ok(bytes) => decode_document(bytes, None)
            .map(Some)
            .map_err(|e| format!("{} • {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} • {e}", path.display())),
    }
}

pub fn read_with_encoding(
    path: &std::path::Path,
    manual: Option<&'static encoding_rs::Encoding>,
) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} • {e}", path.display()))?;
    decode_document(bytes, manual).map_err(|e| format!("{} • {e}", path.display()))
}

fn decode_document(
    bytes: Vec<u8>,
    manual: Option<&'static encoding_rs::Encoding>,
) -> Result<String, String> {
    use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
    use encoding_rs::Encoding;
    let (encoding, skip) = if let Some(bom) = Encoding::for_bom(&bytes) {
        bom
    } else if let Some(enc) = manual {
        (enc, 0)
    } else {
        if std::str::from_utf8(&bytes).is_ok() {
            return String::from_utf8(bytes).map_err(|e| e.to_string());
        }
        let mut detector = EncodingDetector::new(Iso2022JpDetection::Allow);
        detector.feed(&bytes, true);
        (detector.guess(None, Utf8Detection::Allow), 0)
    };
    encoding
        .decode_without_bom_handling_and_without_replacement(&bytes[skip..])
        .map(|s| s.into_owned())
        .ok_or_else(|| format!("Invalid {} data", encoding.name()))
}

#[cfg(test)]
mod document_encoding {
    use super::decode_document;
    use encoding_rs::*;
    #[test]
    fn legacy_subtitle_encodings() {
        for (enc, text) in [
            (
                WINDOWS_1250,
                "Zażółć gęślą jaźń. Później wrócę do Łodzi, żeby odwiedzić siostrę.",
            ),
            (
                ISO_8859_2,
                "Właśnie wróciłem z Łodzi. Muszę jeszcze kupić książkę dla siostry.",
            ),
            (
                WINDOWS_1251,
                "Сегодня вечером я обязательно вернусь домой. Ты будешь меня ждать?",
            ),
            (
                WINDOWS_1252,
                "L’été dernier, j’ai traversé la rivière près de l’église. Très bien !",
            ),
            (
                WINDOWS_1253,
                "Καλημέρα σας. Μπορείτε να μου πείτε τι ώρα είναι τώρα;",
            ),
            (
                SHIFT_JIS,
                "今日はとてもいい天気ですね。一緒に公園へ行きませんか。",
            ),
        ] {
            let input = format!("1\r\n00:00:01,040 --> 00:00:03,510\r\n{text}\r\n");
            let (bytes, _, err) = enc.encode(&input);
            assert!(!err);
            assert_eq!(
                decode_document(bytes.to_vec(), None).unwrap(),
                input,
                "{}",
                enc.name()
            );
        }
    }

    #[test]
    fn manual_short_polish_and_bom_priority() {
        for enc in [WINDOWS_1250, ISO_8859_2] {
            let text = "ą ś ź";
            let (bytes, _, _) = enc.encode(text);
            assert_eq!(decode_document(bytes.to_vec(), Some(enc)).unwrap(), text);
            assert_eq!(
                decode_document(format!("\u{feff}{text}").into_bytes(), Some(enc)).unwrap(),
                text
            );
        }
        let text = "\x1b$Btest\x1b(B";
        assert_eq!(
            decode_document(text.as_bytes().to_vec(), None).unwrap(),
            text
        );
    }

    #[test]
    fn unicode_and_bad_bom() {
        let s = "Łódź — Київ 日本語";
        for bytes in [
            s.as_bytes().to_vec(),
            format!("\u{feff}{s}").into_bytes(),
            format!("\u{feff}{s}")
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect(),
            format!("\u{feff}{s}")
                .encode_utf16()
                .flat_map(u16::to_be_bytes)
                .collect(),
        ] {
            assert_eq!(decode_document(bytes, None).unwrap(), s);
        }
        assert!(decode_document(vec![0xff, 0xfe, 65], None).is_err());
    }
}

pub fn entry<'a>(data: &'a str, key: &str) -> Option<&'a str> {
    data.lines()
        .filter_map(|s| s.split_once('='))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        .map(|(_, v)| v.trim().trim_matches('"'))
        .filter(|v| !v.is_empty())
}

pub fn preset_keys(data: &str) -> Vec<(&'static str, String)> {
    let mut result = Vec::new();
    for (action, id) in [
        ("NewProject", "new"),
        ("OpenProject", "project"),
        ("Save", "save"),
        ("Undo", "undo"),
        ("Redo", "redo"),
        ("Find", "find"),
        ("FindNext", "again"),
        ("Goto", "goto"),
        ("Delay", "delay"),
        ("Play", "play"),
        ("Stop", "stop"),
        ("ZoomIn", "zoom_in"),
        ("ZoomOut", "zoom_out"),
    ] {
        let Some(value) = entry(data, &format!("Action{action}[Normal]")) else {
            continue;
        };
        let binding = if let Ok(code) = value.parse::<u16>() {
            let key = match code & 255 {
                0 => String::new(),
                112..=135 => format!("F{}", (code & 255) - 111),
                k @ (48..=57 | 65..=90) => (k as u8 as char).to_string(),
                _ => continue,
            };
            format!(
                "{}{}{}{}",
                if code & 0x4000 != 0 { "Ctrl+" } else { "" },
                if code & 0x8000 != 0 { "Alt+" } else { "" },
                if code & 0x2000 != 0 { "Shift+" } else { "" },
                key
            )
        } else {
            value.to_owned()
        };
        if binding.is_empty()
            || binding.starts_with("Ctrl+")
            || binding.starts_with("Alt+")
            || binding.starts_with('F')
        {
            result.push((id, binding))
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent() {
        let mut list = vec![];
        for n in 0..10 {
            remember(&mut list, format!("{n}.vssprj").into())
        }
        remember(&mut list, "3.vssprj".into());
        assert_eq!(list.len(), 8);
        assert_eq!(list[0], PathBuf::from("3.vssprj"));
        assert_eq!(list[1], PathBuf::from("9.vssprj"));
        assert!(!list.contains(&PathBuf::from("1.vssprj")))
    }
    #[test]
    fn project() {
        let data = decode(
            "\u{feff}[VisualSubsync]\r\nsubtitlesfile = \"Zażółć=2.ass\"\r\nVideoSource= "
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect(),
        )
        .unwrap();
        assert_eq!(entry(&data, "SubtitlesFile"), Some("Zażółć=2.ass"));
        assert_eq!(entry(&data, "VideoSource"), None)
    }
    #[test]
    fn ini() {
        assert_eq!(
            preset_keys("[Hotkeys]\nActionFind[Normal]=16454\nActionStop[Normal]=F6"),
            [("find", "Ctrl+F".into()), ("stop", "F6".into())]
        )
    }
}

use std::path::Path;
#[derive(Default, Clone)]
pub struct Project {
    pub legacy: bool,
    pub media: Option<PathBuf>,
    pub subs: PathBuf,
    pub refs: [Option<PathBuf>; 2],
    pub tc: u64,
    pub filter: usize,
    pub track: Option<usize>,
    pub center: bool,
    pub video: bool,
    pub show: [bool; 2],
    pub order: Option<usize>,
    pub frames: Option<bool>,
    pub border: Option<bool>,
    pub width: Option<u32>,
    pub range: Option<(u64, u64)>,
    pub focus: Option<u64>,
    pub narrator_footer: Option<u64>,
    pub gain: i32,
    pub extra: Vec<(&'static str, String)>,
}
impl Project {
    pub fn parse(path: &Path, text: &str) -> Result<Self, String> {
        Self::parse_with_media(path, text, |_| true)
    }

    pub fn parse_with_media(
        path: &Path,
        text: &str,
        mut available: impl FnMut(&Path) -> bool,
    ) -> Result<Self, String> {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let header = lines
            .find(|l| l.trim().starts_with('['))
            .unwrap_or("")
            .trim();
        let legacy = header.eq_ignore_ascii_case("[VisualSubsync]");
        if !legacy && !header.eq_ignore_ascii_case("[VisualSubsyncRS]") {
            return Err("VisualSubSync • *.vssprj".into());
        }
        let section = lines
            .take_while(|l| !l.trim().starts_with('['))
            .collect::<Vec<_>>()
            .join("\n");
        let get = |key: &str| entry(&section, key);
        let num = |key: &str| get(key)?.parse::<u64>().ok();
        let flag = |key: &str| match get(key)?.to_ascii_lowercase().as_str() {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        };
        let file = |key: &str| get(key).map(|p| path.parent().unwrap_or(Path::new("")).join(p));
        let refs = [
            file("SubtitlesVO"),
            file("SubtitlesVO_2").or_else(|| file("SubtitlesVO2")),
        ];
        let time = |key: &str| num(key).filter(|&t| t < 36_000_000_000);
        let range = time("WAVDisplayerPositionStartMs")
            .zip(time("WAVDisplayerPositionStopMs"))
            .filter(|(a, b)| b > a);
        let extra = Self::extras(&section);
        Ok(Self {
            legacy,
            media: file("VideoSource")
                .filter(|p| available(p))
                .or_else(|| file("WAVFile").filter(|p| available(p))),
            subs: file("SubtitlesFile").unwrap_or_default(),
            tc: time("StartTimeMs").unwrap_or(0),
            filter: num("Filter").filter(|&i| i < 4).unwrap_or(0) as usize,
            track: num("AudioTrack")
                .or_else(|| num("SelectedAudioTrackOnExtract"))
                .and_then(|v| usize::try_from(v).ok()),
            center: flag("CenterChannel").unwrap_or(false),
            video: flag("ShowVideo").unwrap_or(true),
            show: [
                flag("ShowVO").unwrap_or(refs[0].is_some()),
                flag("ShowVO_2").unwrap_or(refs[1].is_some()),
            ],
            refs,
            order: num("PanelOrder").filter(|&n| n < 6).map(|n| n as usize),
            frames: flag("FrameTime"),
            border: flag("SubtitleBorder"),
            width: num("VideoPanelWidth")
                .filter(|&n| (1..=32768).contains(&n))
                .map(|n| n as u32),
            range,
            focus: time("FocusedTimeMs"),
            narrator_footer: time("NarratorFooterMs"),
            gain: num("WAVDisplayerVerticalScaling")
                .unwrap_or(100)
                .clamp(25, 800) as i32,
            extra,
        })
    }
    pub fn read_tracks(
        &mut self,
        missing: &mut Vec<PathBuf>,
    ) -> Result<(Option<String>, [Option<String>; 2]), String> {
        let mut read = |slot: &mut Option<PathBuf>| {
            let Some(path) = slot else {
                return Ok::<_, String>(None);
            };
            let text = read_link(path)?;
            if text.is_none() {
                missing.push(slot.take().unwrap());
            }
            Ok(text)
        };
        let mut main = (!self.subs.as_os_str().is_empty()).then(|| self.subs.clone());
        let source = read(&mut main)?;
        self.subs = main.unwrap_or_default();
        Ok((source, [read(&mut self.refs[0])?, read(&mut self.refs[1])?]))
    }

    pub fn extras(section: &str) -> Vec<(&'static str, String)> {
        let get = |key: &str| entry(section, key);
        let mut extra = Vec::new();
        for (k, default) in [
            ("DetachedVideo", "0"),
            ("Dictionary", ""),
            ("VideoPanelHeight", "0"),
            ("VideoWindowNormalLeft", "0"),
            ("VideoWindowNormalTop", "0"),
            ("VideoWindowNormalWidth", "0"),
            ("VideoWindowNormalHeight", "0"),
            ("Presets", ""),
        ] {
            extra.push((k, get(k).unwrap_or(default).to_owned()));
        }
        extra
    }
    pub fn encode(&self, path: &Path) -> String {
        let file = |p: Option<&Path>| {
            p.map(|p| {
                p.strip_prefix(path.parent().unwrap_or(Path::new("")))
                    .unwrap_or(p)
                    .display()
                    .to_string()
            })
            .unwrap_or_default()
        };
        let mut data = String::from("[VisualSubsyncRS]\r\n");
        macro_rules! field {
            ($k:expr,$v:expr) => {
                data.push_str(&format!("{}={}\r\n", $k, $v))
            };
        }
        field!("VideoSource", file(self.media.as_deref()));
        field!("Filter", self.filter);
        if let Some(track) = self.track {
            field!("AudioTrack", track);
        }
        field!("CenterChannel", self.center as u8);
        field!("SubtitlesFile", file(Some(&self.subs)));
        field!("SubtitlesVO", file(self.refs[0].as_deref()));
        field!("SubtitlesVO_2", file(self.refs[1].as_deref()));
        field!("ShowVideo", self.video as u8);
        field!("ShowVO", self.show[0] as u8);
        field!("ShowVO_2", self.show[1] as u8);
        field!("PanelOrder", self.order.unwrap_or(0));
        field!("FrameTime", self.frames.unwrap_or(false) as u8);
        field!("SubtitleBorder", self.border.unwrap_or(false) as u8);
        field!("VideoPanelWidth", self.width.unwrap_or(0));
        field!("StartTimeMs", self.tc);
        if let Some((a, b)) = self.range {
            field!("WAVDisplayerPositionStartMs", a);
            field!("WAVDisplayerPositionStopMs", b);
        }
        if let Some(t) = self.narrator_footer {
            field!("NarratorFooterMs", t);
        }
        if let Some(t) = self.focus {
            field!("FocusedTimeMs", t);
        }
        field!("WAVDisplayerVerticalScaling", self.gain);
        for (k, v) in &self.extra {
            field!(k, v);
        }
        data
    }
}
#[cfg(test)]
mod format_tests {
    use super::*;
    #[test]
    fn legacy_to_rs() {
        let path = Path::new("folder/x.vssprj");
        let text = "\u{feff}[VisualSubsync]\r\nVideoSource=väg.mp4\r\nPeakFile=old.peak\r\nWAVFile=old.wav\r\nSubtitlesFile=tłumaczenie.ass\r\nSubtitlesVO2=second.srt\r\nShowVO=0\r\nShowVideo=True\r\nVideoWindowNormalLeft=-720\r\nWAVDisplayerPositionStartMs=101440\r\nWAVDisplayerPositionStopMs=113440\r\nFocusedTimeMs=107440\r\nWAVDisplayerVerticalScaling=130";
        let data = decode(text.encode_utf16().flat_map(u16::to_le_bytes).collect()).unwrap();
        let p = Project::parse(path, &data).unwrap();
        assert!(p.legacy && p.video);
        let out = p.encode(path);
        assert!(!out.contains("NarratorFooterMs"));
        assert!(out.starts_with("[VisualSubsyncRS]\r\nVideoSource=väg.mp4\r\n"));
        assert!(!out.contains("PeakFile") && !out.contains("old.wav"));
        assert!(out.contains("VideoWindowNormalLeft=-720"));
        assert!(out.contains("SubtitlesVO_2=second.srt"));
        let q = Project::parse(path, &out).unwrap();
        assert!(!q.legacy);
        assert_eq!(q.range, Some((101440, 113440)));
        assert_eq!(q.focus, Some(107440));
        assert_eq!(q.gain, 130);
        assert_eq!(q.refs, p.refs);
        assert_eq!(q.subs, p.subs);
    }
    #[test]
    fn options() {
        let path = Path::new("test.vssprj");
        let p=Project::parse(path,"\u{feff}[VisualSubsyncRS]\nSubtitlesFile=a=b.srt\nFilter=3\nDictionary=sv_SE.dic\nNarratorFooterMs=2500456\nAudioTrack=2\nCenterChannel=1\nPanelOrder=5\nFrameTime=1\nShowVO=1\nShowVO_2=0\nSubtitleBorder=0\nStartTimeMs=3600000\nWAVDisplayerPositionStartMs=9\nWAVDisplayerPositionStopMs=2").unwrap();
        let q = Project::parse(path, &p.encode(path)).unwrap();
        assert_eq!(q.narrator_footer, Some(2500456));
        assert!(
            q.extra
                .iter()
                .any(|(k, v)| *k == "Dictionary" && v == "sv_SE.dic")
        );
        assert_eq!((q.track, q.filter, q.center), (Some(2), 3, true));
        assert_eq!(
            (q.order, q.frames, q.border),
            (Some(5), Some(true), Some(false))
        );
        assert_eq!(q.show, [true, false]);
        assert_eq!(q.tc, 3600000);
        assert_eq!(q.range, None);
        assert!(Project::parse(path, "[other]\nSubtitlesFile=f.srt").is_err());
    }
}

#[test]
fn missing_project_links_are_independent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("episode.vssprj");
    let text = "[VisualSubsyncRS]\nSubtitlesFile=a.ass\nSubtitlesVO=b.srt\nSubtitlesVO_2=c.srt\nVideoSource=x.mp4\nWAVFile=x.wav";
    std::fs::write(dir.path().join("c.srt"), "second").unwrap();
    std::fs::write(dir.path().join("x.wav"), "").unwrap();
    let mut p = Project::parse_with_media(&path, text, Path::is_file).unwrap();
    assert_eq!(p.media, Some(dir.path().join("x.wav")));
    let mut missing = vec![];
    let (main, refs) = p.read_tracks(&mut missing).unwrap();
    assert!(main.is_none() && p.subs.as_os_str().is_empty());
    assert_eq!(refs, [None, Some("second".into())]);
    assert!(p.refs[0].is_none() && p.refs[1].is_some());
    assert_eq!(missing.len(), 2);
    std::fs::write(dir.path().join("a.ass"), "translation").unwrap();
    let mut p = Project::parse(&path, text).unwrap();
    assert_eq!(
        p.read_tracks(&mut missing).unwrap().0.as_deref(),
        Some("translation")
    );
    assert!(read_link(dir.path()).is_err());
    let mut empty = Project::parse(&path, "[VisualSubsyncRS]").unwrap();
    assert_eq!(
        empty.read_tracks(&mut missing).unwrap(),
        (None, [None, None])
    );
}
