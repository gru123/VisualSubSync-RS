// Numeric limits and explicit dual-speaker conventions from Netflix Partner Help.
// Article IDs resolve at https://partnerhelp.netflixstudios.com/hc/en-us/articles/{id}
pub const MAX_MS: u64 = 7000;
pub struct Guide {
    pub code: &'static str,
    pub name: &'static str,
    pub article: u64,
    // Translation adult/child, then SDH adult/child.
    cps: [u64; 4],
    line: [u64; 2],
    space: Option<bool>,
    second_only: bool,
    ellipsis: bool,
}

#[rustfmt::skip]
pub static GUIDES: &[Guide] = &[
    Guide { code: "af", name: "Afrikaans", article: 47532730483347, cps: [17, 17, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "ar", name: "Arabic", article: 215517947, cps: [20, 17, 23, 20], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "bn", name: "Bangla", article: 4483351778963, cps: [22, 18, 22, 18], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "eu", name: "Basque", article: 5521178339731, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "bg", name: "Bulgarian", article: 115002941367, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: true, ellipsis: true },
    Guide { code: "ca", name: "Catalan", article: 5519503237779, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "zh-Hans", name: "Chinese Simplified", article: 215986007, cps: [9, 7, 11, 9], line: [16, 18], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "zh-Hant", name: "Chinese Traditional", article: 215994807, cps: [9, 7, 11, 9], line: [16, 18], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "hr", name: "Croatian", article: 115002790368, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "cs", name: "Czech", article: 115002884887, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "da", name: "Danish", article: 216014347, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "nl", name: "Dutch", article: 215350158, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: true, ellipsis: true },
    Guide { code: "en-GB", name: "English UK", article: 30806198616339, cps: [20, 17, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "en-US", name: "English USA", article: 217350977, cps: [20, 17, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "fil", name: "Filipino", article: 4480978897939, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "fi", name: "Finnish", article: 215087558, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "fr-CA", name: "French Canada", article: 42738240066835, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "fr-FR", name: "French France", article: 217351577, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "gl", name: "Galician", article: 5517261090451, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "de", name: "German", article: 217351587, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "el", name: "Greek", article: 235511047, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "he", name: "Hebrew", article: 220636427, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: true, ellipsis: true },
    Guide { code: "hi", name: "Hindi", article: 115003196707, cps: [22, 18, 25, 20], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "hu", name: "Hungarian", article: 115003064248, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "is", name: "Icelandic", article: 360063377373, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "id", name: "Indonesian", article: 216009727, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "ga", name: "Irish", article: 43418149359507, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "it", name: "Italian", article: 215349898, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "ja", name: "Japanese", article: 215767517, cps: [4, 4, 7, 7], line: [13, 16], space: None, second_only: false, ellipsis: false },
    Guide { code: "kn", name: "Kannada", article: 4482685308819, cps: [22, 18, 22, 18], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "ko", name: "Korean", article: 216001127, cps: [12, 9, 14, 11], line: [16, 16], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "ms", name: "Malay", article: 115002675707, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "ml", name: "Malayalam", article: 4482522640275, cps: [22, 18, 22, 18], line: [42, 42], space: Some(true), second_only: false, ellipsis: false },
    Guide { code: "mr", name: "Marathi", article: 4483518309907, cps: [22, 18, 22, 18], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "no", name: "Norwegian", article: 216015647, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "pl", name: "Polish", article: 216787928, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "pt-BR", name: "Portuguese Brazil", article: 215600497, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "pt-PT", name: "Portuguese EMEA", article: 216787938, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "ro", name: "Romanian", article: 220294068, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "ru", name: "Russian", article: 215346638, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "se", name: "Sámi Northern", article: 26676366377747, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "sr", name: "Serbian", article: 115002813348, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: true, ellipsis: true },
    Guide { code: "sk", name: "Slovak", article: 115002812588, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "es", name: "Spanish Latin America Spain", article: 217349997, cps: [17, 13, 17, 13], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "sv", name: "Swedish", article: 216014517, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "ta", name: "Tamil", article: 4481912003987, cps: [22, 18, 22, 18], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "te", name: "Telugu", article: 4482320288787, cps: [22, 18, 22, 18], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "th", name: "Thai", article: 220448308, cps: [17, 13, 20, 17], line: [35, 35], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "tr", name: "Turkish", article: 215342858, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "uk", name: "Ukrainian", article: 115002229068, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "vi", name: "Vietnamese", article: 220447048, cps: [17, 13, 20, 17], line: [42, 42], space: Some(true), second_only: false, ellipsis: true },
    Guide { code: "cy", name: "Welsh", article: 4490075626771, cps: [17, 13, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
    Guide { code: "zu", name: "Zulu", article: 40460648109715, cps: [17, 17, 20, 17], line: [42, 42], space: Some(false), second_only: false, ellipsis: true },
];

pub fn find(code: &str) -> Option<&'static Guide> {
    let code = match code {
        "en" => "en-US",
        "fr" => "fr-FR",
        "pt" => "pt-PT",
        "zh" | "zh-CN" | "zh_CN" => "zh-Hans",
        "zh-TW" | "zh_TW" | "zh-HK" => "zh-Hant",
        "nb" | "nn" => "no",
        "tl" => "fil",
        _ => code,
    };
    GUIDES.iter().find(|g| g.code.eq_ignore_ascii_case(code))
        .or_else(|| code.split_once(['_', '-']).and_then(|(base,region)| {
            GUIDES.iter().find(|g| g.code.split_once('-').is_some_and(|(a,b)|a.eq_ignore_ascii_case(base) && b.eq_ignore_ascii_case(region)))
            .or_else(||find(base))
        }))
}

#[derive(Clone,Copy)]
pub struct Limits {
    pub max: u64,
    pub cps: u64,
    pub line: u64,
}

impl Guide {
    pub fn limits(&self, children: bool, sdh: bool) -> Limits {
        Limits {max: MAX_MS, cps: self.cps[2*sdh as usize + children as usize], line: self.line[sdh as usize]}
    }

    // Work in half characters to avoid rounding each line independently.
    fn units(&self, c:char) -> u64 {
        match self.code {
            "ja" if c.is_ascii() || ('\u{ff61}'..='\u{ff9f}').contains(&c) => 1,
            "ko" if c.is_ascii() || c.is_whitespace() || matches!(c as u32,0xc0..=0x24f|0x2010..=0x2027|0x3001..=0x3002) => 1,
            "th" if matches!(c as u32,0xe31|0xe34..=0xe3a|0xe47..=0xe4e) => 0,
            _ => 2,
        }
    }

    pub fn measure(&self, clean:&str, duration:u64) -> (f64,f64) {
        let mut total=0;
        let mut longest=0;
        for line in clean.lines() {
            let units = line.chars().map(|c|self.units(c)).sum::<u64>();
            total+=units;
            longest=longest.max(units);
        }
        (total as f64 * 500. / duration.max(1) as f64, longest as f64 / 2.)
    }

    pub fn style(&self, clean:&str) -> (bool,bool) {
        let mut lines=clean.lines().map(str::trim_start);
        let dual=match (lines.next(),lines.next(),lines.next(),self.space) {
            (Some(a),Some(b),None,Some(space)) if b.starts_with('-') => {
                let wrong=|s:&str| s.strip_prefix('-').is_some_and(|v|v.starts_with(' ')!=space);
                wrong(b) || (a.starts_with('-') && (self.second_only || wrong(a)))
            }
            _=>false,
        };
        (self.ellipsis && clean.contains("..."),dual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_and_modes() {
        assert_eq!(GUIDES.len(),53);
        for g in GUIDES {
            assert_eq!(find(g.code).unwrap().article,g.article);
            assert!(g.cps.iter().chain(&g.line).all(|n|*n>0));
        }
        let pl=find("pl_PL").unwrap();
        assert_eq!(pl.limits(true,false).cps,13);
        assert_eq!(pl.limits(false,true).cps,20);
        assert_eq!(find("zh_TW").unwrap().limits(false,true).line,18);
        assert_eq!(find("es-419").unwrap().limits(false,true).cps,17);
        assert!(find("und").is_none());
    }
    #[test]
    fn counting_and_style() {
        assert_eq!(find("ja").unwrap().measure("日A\n本",1000),(2.5,1.5));
        assert_eq!(find("ko").unwrap().measure("한 A",1000),(2.,2.));
        assert_eq!(find("th").unwrap().measure("กิ่",1000),(1.,1.));
        assert_eq!(find("pl").unwrap().style("-Tak...\n-Nie"),(true,true));
        assert_eq!(find("en_GB").unwrap().style("-Yes\n-No"),(false,false));
        assert!(find("nl").unwrap().style("-Ja\n-Nee").1);
    }
}
