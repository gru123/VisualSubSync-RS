use std::{cell::Cell, collections::HashMap, sync::LazyLock};

#[derive(Default, Clone, Copy, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Language {
    Pl,
    #[default]
    En,
    Fr,
    It,
    EsEs,
    Es419,
    De,
    El,
    Uk,
    ZhHans,
    ZhHant,
    Ja,
    Ko,
}
// English first, then ascending locale code (including region).
pub const LANGUAGES: &[(Language, &str)] = &[
    (Language::En, "English"),
    (Language::De, "Deutsch"),
    (Language::El, "Ελληνικά"),
    (Language::Es419, "Español (Latinoamérica)"),
    (Language::EsEs, "Español (España)"),
    (Language::Fr, "Français"),
    (Language::It, "Italiano"),
    (Language::Ja, "日本語"),
    (Language::Ko, "한국어"),
    (Language::Pl, "Polski"),
    (Language::Uk, "Українська"),
    (Language::ZhHans, "简体中文"),
    (Language::ZhHant, "繁體中文"),
];
thread_local! {static LANGUAGE:Cell<Language>=const {Cell::new(Language::En)};}
pub fn current() -> Language {
    LANGUAGE.get()
}
pub fn select(language: Language) {
    LANGUAGE.set(language)
}

type Catalog = HashMap<String, String>;
fn catalog(source: &str) -> Catalog {
    serde_json::from_str(source).expect("invalid UI catalog")
}
static EN: LazyLock<Catalog> = LazyLock::new(|| catalog(include_str!("../locales/en.json")));
impl Language {
    fn catalog(self) -> &'static Catalog {
        match self {
            Self::En => &EN,
            Self::Ja => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/ja.json")));
                &DATA
            }
            Self::Ko => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/ko.json")));
                &DATA
            }
            Self::ZhHans => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/zh-Hans.json")));
                &DATA
            }
            Self::ZhHant => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/zh-Hant.json")));
                &DATA
            }
            Self::Uk => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/uk.json")));
                &DATA
            }
            Self::El => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/el.json")));
                &DATA
            }
            Self::De => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/de.json")));
                &DATA
            }
            Self::Pl => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/pl.json")));
                &DATA
            }
            Self::Fr => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/fr.json")));
                &DATA
            }
            Self::It => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/it.json")));
                &DATA
            }
            Self::EsEs => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/es-ES.json")));
                &DATA
            }
            Self::Es419 => {
                static DATA: LazyLock<Catalog> =
                    LazyLock::new(|| catalog(include_str!("../locales/es-419.json")));
                &DATA
            }
        }
    }
}
pub fn tr(key: &'static str) -> &'static str {
    translate(key)
}
pub fn translate(input: &str) -> &str {
    current().translate(input)
}

impl Language {
    pub(crate) fn translate(self, input: &str) -> &str {
        self.catalog()
            .get(input)
            .or_else(|| EN.get(input))
            .map_or(input, String::as_str)
    }
}

pub fn counted(key: &'static str, n: usize) -> String {
    let lang = current();
    let form = lang.count_form(n);
    let text = if form.is_empty() {
        tr(key)
    } else {
        lang.catalog()
            .get(&format!("{key}.{form}"))
            .map_or_else(|| tr(key), String::as_str)
    };
    text.replace("{n}", &n.to_string())
}

impl Language {
    // Integer counts. The unsuffixed entry is the general (or many) form.
    fn count_form(self, n: usize) -> &'static str {
        match self {
            Self::Ja | Self::Ko | Self::ZhHans | Self::ZhHant => "",
            Self::Fr if n == 0 => "one",
            _ if n == 1 => "one",
            Self::Uk if n % 10 == 1 && n % 100 != 11 => "one",
            Self::Pl | Self::Uk
                if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) =>
            {
                "few"
            }
            _ => "",
        }
    }
}

#[test]
fn integer_counts() {
    use Language::*;
    let saved = current();
    for (lang, counts) in [
        (
            Pl,
            [
                "plików", "plik", "pliki", "plików", "plików", "plików", "plików", "pliki",
            ],
        ),
        (
            Uk,
            [
                "файлів",
                "файл",
                "файли",
                "файлів",
                "файлів",
                "файлів",
                "файл",
                "файли",
            ],
        ),
    ] {
        select(lang);
        for (n, word) in [0, 1, 2, 5, 12, 14, 21, 22].into_iter().zip(counts) {
            assert!(counted("files_deleted", n).contains(&format!("{n} {word} ")));
        }
    }
    for n in [21, 31, 101] {
        assert_eq!(Pl.count_form(n), "");
        assert_eq!(Uk.count_form(n), "one");
    }
    for n in [11, 12, 13, 14, 111, 112, 113, 114] {
        assert_eq!(Pl.count_form(n), "");
        assert_eq!(Uk.count_form(n), "");
    }
    assert_eq!(Fr.count_form(0), "one");
    assert_eq!(El.count_form(0), "");
    select(saved);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_menu_order() {
        use Language::*;
        let order: Vec<_> = LANGUAGES.iter().map(|&(lang, _)| lang).collect();
        assert!(
            order
                == [
                    En, De, El, Es419, EsEs, Fr, It, Ja, Ko, Pl, Uk, ZhHans, ZhHant
                ]
        );
    }

    #[test]
    fn switch_languages_and_render_counts() {
        let saved = current();
        for &(language, _) in LANGUAGES {
            let json = serde_json::to_string(&language).unwrap();
            select(serde_json::from_str(&json).unwrap());
            assert!(current() == language);
            assert_eq!(tr("assigned"), language.catalog()["assigned"]);
            assert!(counted("assigned", 42).contains("42"));
            assert_eq!(tr("unknown.key"), "unknown.key");
        }
        select(saved);
    }

    #[test]
    fn japanese_and_korean() {
        let saved = current();
        for (lang, file, female, male) in [
            (Language::Ja, "ファイル", "女", "男"),
            (Language::Ko, "파일", "여", "남"),
        ] {
            select(lang);
            assert_eq!(tr("file"), file);
            assert_eq!((tr("f"), tr("m")), (female, male));
            for n in [0, 1, 2, 12, 21, 22] {
                assert_eq!(lang.count_form(n), "");
                assert_eq!(
                    counted("assigned", n),
                    tr("assigned").replace("{n}", &n.to_string())
                );
            }
        }
        select(saved);
    }

    #[test]
    fn chinese_variants() {
        let saved = current();
        for (lang, file) in [(Language::ZhHans, "文件"), (Language::ZhHant, "檔案")] {
            select(lang);
            assert_eq!(tr("file"), file);
            assert_eq!((tr("f"), tr("m")), ("女", "男"));
            for n in [0, 1, 2, 12, 21, 101] {
                assert_eq!(lang.count_form(n), "");
                assert_eq!(
                    counted("files_deleted", n).replace("{total}", "120"),
                    if lang == Language::ZhHans {
                        format!("已删除 {n} 个文件（共 120 个）")
                    } else {
                        format!("已刪除 {n} 個檔案（共 120 個）")
                    }
                );
            }
        }
        select(saved);
    }

    #[test]
    fn grammatical_gender() {
        use Language::*;
        for (lang, female, male) in [
            (Pl, "Ż", "M"),
            (De, "W", "M"),
            (El, "Θ", "Α"),
            (Uk, "Ж", "Ч"),
        ] {
            assert_eq!(lang.catalog()["f"], female);
            assert_eq!(lang.catalog()["m"], male);
        }
    }

    #[test]
    fn worker_messages() {
        let saved = current();
        for &(lang, _) in LANGUAGES {
            select(lang);
            assert_eq!(
                lang.message("loading_audio • error (1)"),
                format!("{} • error (1)", tr("loading_audio"))
            );
            for key in ["srt.invalid", "ass.invalid", "ffprobe.path", "ffmpeg.path"] {
                let input = format!("{} 42", EN[key]);
                assert_eq!(message(&input), format!("{} 42", tr(key)));
            }
        }
        select(saved);
    }

    #[test]
    fn report_error_counts() {
        let saved = current();
        for (language, expected) in [
            (
                Language::Pl,
                [
                    "1 błąd",
                    "2 błędy",
                    "5 błędów",
                    "12 błędów",
                    "21 błędów",
                    "22 błędy",
                ],
            ),
            (
                Language::Uk,
                [
                    "1 помилка",
                    "2 помилки",
                    "5 помилок",
                    "12 помилок",
                    "21 помилка",
                    "22 помилки",
                ],
            ),
        ] {
            select(language);
            for (n, label) in [1, 2, 5, 12, 21, 22].into_iter().zip(expected) {
                assert_eq!(counted("count.errors", n), label);
            }
        }
        select(saved);
    }

    #[test]
    fn catalogs_agree() {
        assert!(LANGUAGES[0].0 == Language::default());
        for &(language, label) in LANGUAGES {
            let data = language.catalog();
            let slavic = matches!(language, Language::Pl | Language::Uk);
            let counters = EN.keys().filter_map(|key| key.strip_suffix(".one"));
            let extra = if slavic { counters.clone().count() } else { 0 };
            assert_eq!(EN.len() + extra, data.len(), "{label}");
            for key in counters {
                assert_eq!(data[key].matches("{n}").count(), 1, "{label} {key}");
                for n in [0, 1, 2, 5, 11, 12, 21, 22, 31, 101] {
                    let form = language.count_form(n);
                    if !form.is_empty() {
                        let value = &data[&format!("{key}.{form}")];
                        assert_eq!(value.matches("{n}").count(), 1);
                        assert_eq!(value.contains("{total}"), key == "files_deleted");
                    }
                }
            }
            for (key, value) in EN.iter() {
                let translated = &data[key];
                assert!(!translated.trim().is_empty(), "{label} {key}");
                for token in ["{n}", "{total}"] {
                    assert_eq!(
                        value.matches(token).count(),
                        translated.matches(token).count(),
                        "{label} {key}"
                    );
                }
            }
        }
    }
}

// Some parsers and external tools run on worker threads without a UI locale.
// Translate their known error prefixes here, preserving line numbers and OS details.
pub fn message(input: &str) -> std::borrow::Cow<'_, str> {
    current().message(input)
}

impl Language {
    pub fn message(self, input: &str) -> std::borrow::Cow<'_, str> {
        if let Some((stage, detail)) = input.split_once(" • ")
            && EN.contains_key(stage)
        {
            return format!("{} • {detail}", self.translate(stage)).into();
        }
        for (prefix, key) in [
            ("Invalid ASS Dialogue entry on line ", "ass.invalid"),
            ("Invalid subtitle number ", "srt.invalid"),
            ("Check that ffprobe is on your PATH. ", "ffprobe.path"),
            ("Check that ffmpeg is on your PATH. ", "ffmpeg.path"),
        ] {
            if let Some(detail) = input.strip_prefix(prefix) {
                return format!("{} {detail}", self.translate(key)).into();
            }
        }
        self.translate(input).into()
    }
}
