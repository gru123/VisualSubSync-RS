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
        Self {
            new_paragraph_s: 1.0,
            medium_pause_s: 3.0,
            long_pause_s: 6.0,
            new_timecode_s: 10.0,
            medium_marker: " / ".to_string(),
            long_marker: " // ".to_string(),
            card_actors: vec!["CARD".to_string(), "TITLE".to_string(), "FN".to_string()],
            highlight_markers: vec!["(omitted)".to_string(), "(FN)".to_string()],
            card_color: "FFFF00".to_string(),
            highlight_color: "FF0000".to_string(),
            paragraph_spacing_pt: 6.0,
            font: "Arial".to_string(),
            font_size_pt: 12.0,
            indent_cm: 4.0,
            page_numbers: true,
            title: "Title:".to_string(),
            translator: "Translator: XX, phone: XXX-XXX-XXX".to_string(),
            footer_version: "Version: XXX,".to_string(),
            footer_text: "Text: XX,".to_string(),
            footer_narrator: "Narrated by:".to_string(),
            interval_s: 20.0,
        }
    }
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
