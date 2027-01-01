use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub new_paragraph_s: f64,
    pub medium_pause_s: f64,
    pub long_pause_s: f64,
    pub new_timecode_s: f64,

    pub medium_marker: String,
    pub long_marker: String,

    pub card_actors: Vec<String>,
    pub highlight_markers: Vec<String>,
    pub card_color: String,
    pub highlight_color: String,

    pub paragraph_spacing_pt: f64,
    pub font: String,
    pub font_size_pt: f64,
    pub indent_cm: f64,

    pub page_numbers: bool,

    pub title: String,
    pub translator: String,

    pub footer_version: String,
    pub footer_text: String,
    pub footer_narrator: String,

    pub interval_s: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self::localized(crate::i18n::current())
    }
}

impl Config {
    fn localized(language: crate::i18n::Language) -> Self {
        let tr = |key: &'static str| language.translate(key);
        Self {
            new_paragraph_s: 1.0,
            medium_pause_s: 3.0,
            long_pause_s: 6.0,
            new_timecode_s: 10.0,
            medium_marker: " / ".to_string(),
            long_marker: " // ".to_string(),
            card_actors: tr("docx.default.card_actors")
                .split(';')
                .map(str::to_owned)
                .collect(),
            highlight_markers: tr("docx.default.highlight_markers")
                .split(';')
                .map(str::to_owned)
                .collect(),
            card_color: "FFFF00".to_string(),
            highlight_color: "FF0000".to_string(),
            paragraph_spacing_pt: 6.0,
            font: "Arial".to_string(),
            font_size_pt: 12.0,
            indent_cm: 4.0,
            page_numbers: true,
            title: tr("docx.default.title").to_owned(),
            translator: tr("docx.default.translator").to_owned(),
            footer_version: tr("docx.default.footer_version").to_owned(),
            footer_text: tr("docx.default.footer_text").to_owned(),
            footer_narrator: tr("docx.default.footer_narrator").to_owned(),
            interval_s: 20.0,
        }
    }
}

impl Config {
    // Older versions saved every field, including unchanged English defaults.
    pub(super) fn from_settings(bytes: &[u8]) -> serde_json::Result<Self> {
        let mut v: serde_json::Value = serde_json::from_slice(bytes)?;
        Self::omit_defaults(&mut v, Self::localized(crate::i18n::Language::En))?;
        serde_json::from_value(v)
    }

    fn omit_defaults(v: &mut serde_json::Value, defaults: Self) -> serde_json::Result<()> {
        let defaults = serde_json::to_value(defaults)?;
        if let Some(fields) = v.as_object_mut() {
            for key in [
                "title",
                "translator",
                "footer_version",
                "footer_text",
                "footer_narrator",
                "card_actors",
                "highlight_markers",
            ] {
                if fields.get(key) == Some(&defaults[key]) {
                    fields.remove(key);
                }
            }
        }
        Ok(())
    }

    pub(super) fn settings_bytes(&self) -> serde_json::Result<Vec<u8>> {
        let mut v = serde_json::to_value(self)?;
        Self::omit_defaults(&mut v, Self::default())?;
        serde_json::to_vec_pretty(&v)
    }
}

#[test]
fn localized_docx_defaults() {
    use crate::i18n::{Language, select};
    let old = br#"{"title":"Title:","translator":"Jane","footer_text":""}"#;
    select(Language::Pl);
    let cfg = Config::from_settings(old).unwrap();
    assert_eq!(cfg.title, "Tytuł:");
    assert_eq!(cfg.card_actors[0], "NAPIS");
    let bytes = cfg.settings_bytes().unwrap();
    select(Language::De);
    let cfg = Config::from_settings(&bytes).unwrap();
    assert_eq!(cfg.title, "Titel:");
    assert_eq!(cfg.translator, "Jane");
    assert_eq!(cfg.footer_text, "");
}

#[test]
fn english_export_settings() {
    let v = serde_json::to_value(Config::default()).unwrap();
    assert_eq!(v["card_actors"][0], "CARD");
    assert_eq!(v["title"], "Title:");
    assert!(serde_json::from_str::<Config>(r#"{"unknown_field":1}"#).is_err());
    let saved: Config = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(serde_json::to_value(saved).unwrap(), v);
}
