use super::config::Config;
use regex::Regex;
use std::sync::LazyLock;

/// Pojedyncza kwestia (linia Dialogue:) z pliku ASS.
#[derive(Debug, Clone)]
pub struct Zdarzenie {
    pub start: i64, // centisekundy
    pub end: i64,   // centisekundy
    pub name: String,
    pub text: String,
    pub scene: bool,
}

/// Zwraca kod czasowy w formacie "[mm:ss]" albo "[hh:mm:ss]", gdy godziny > 0.
pub fn formatuj_kod_czasowy(cs: i64) -> String {
    let total_s = cs / 100;
    let hh = total_s / 3600;
    let mm = (total_s % 3600) / 60;
    let ss = total_s % 60;
    if hh == 0 {
        format!("[{:02}:{:02}]", mm, ss)
    } else {
        format!("[{:02}:{:02}:{:02}]", hh, mm, ss)
    }
}

/// Czy CARD zawiera któryś ze skonfigurowanych znaczników "czerwonych".
pub fn czy_czerwony_napis(raw: &str, cfg: &Config) -> bool {
    cfg.highlight_markers
        .iter()
        .any(|z| !z.is_empty() && raw.contains(z.as_str()))
}

fn split_keep(text: &str, re: &Regex) -> Vec<String> {
    let mut result = Vec::new();
    let mut last = 0;
    for m in re.find_iter(text) {
        if m.start() > last {
            result.push(text[last..m.start()].to_string());
        }
        result.push(m.as_str().to_string());
        last = m.end();
    }
    if last < text.len() {
        result.push(text[last..].to_string());
    }
    result
}

/// Rozbija surowy tekst kwestii ASS na listę fragmentów (tekst, bold, italic).
///
/// Obsługiwane znaczniki:
///   \N              -> spacja (łamanie linii w napisach)
///   {\i1}           -> włącz kursywę
///   {\i0} / {\i}    -> wyłącz kursywę
///   {\an8}          -> usuwane (pozycja napisu, nieistotne dla lektora)
///   [ ... ]         -> tekst w nawiasach kwadratowych pogrubiony (np. [ŚMIECH])
///   inne {\...}     -> usuwane (pozostałe tagi override ASS)
pub fn rozbij_na_runy(raw: &str) -> Vec<(String, bool, bool)> {
    static RE_SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" {2,}").unwrap());
    static RE_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\\[^}]*\}").unwrap());
    static RE_SENTINEL: LazyLock<Regex> = LazyLock::new(|| Regex::new("\x01[IB][01]\x01").unwrap());

    let mut text = raw.replace("\\N", " ");
    text = RE_SPACES.replace_all(&text, " ").to_string();

    text = text.replace("{\\i1}", "\x01I1\x01");
    text = text.replace("{\\i0}", "\x01I0\x01");
    text = text.replace("{\\i}", "\x01I0\x01");
    text = text.replace("{\\an8}", "");
    text = RE_TAG.replace_all(&text, "").to_string();

    text = text.replace('[', "\x01B1\x01[");
    text = text.replace(']', "]\x01B0\x01");

    let parts = split_keep(&text, &RE_SENTINEL);

    let mut runy = Vec::new();
    let mut bold = false;
    let mut italic = false;
    for part in parts {
        match part.as_str() {
            "\x01I1\x01" => italic = true,
            "\x01I0\x01" => italic = false,
            "\x01B1\x01" => bold = true,
            "\x01B0\x01" => bold = false,
            "" => {}
            _ => runy.push((part, bold, italic)),
        }
    }
    runy
}

/// Czy cała kwestia składa się wyłącznie z tekstu w nawiasach okrągłych, np. "(Behlül.)"
/// albo "(śmiech) (kaszel)". Takie linie nie dostają kodu czasowego - dostanie go dopiero
/// następna linia, w której jest jakiś tekst poza nawiasem.
pub fn tylko_w_nawiasach(raw: &str) -> bool {
    let tekst: String = rozbij_na_runy(raw).into_iter().map(|(t, _, _)| t).collect();
    if !tekst.contains('(') {
        return false;
    }
    static RE_NAWIAS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^)]*\)").unwrap());
    let reszta = RE_NAWIAS.replace_all(&tekst, "");
    // poza nawiasami nie zostaje ani jedna litera/cyfra (same kropki, spacje itp. nie liczą się)
    !reszta.chars().any(|c| c.is_alphanumeric())
}

/// Tryb kontynuacji tej samej osoby po pauzie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tryb {
    /// Kontynuacja w tym samym akapicie (ew. ze znacznikiem pauzy).
    Kontynuacja,
    /// Nowa linia (nowy akapit) bez znacznika i bez powtórzenia imienia/TC.
    NowaLinia,
    /// Nowa linia (nowy akapit) z pogrubionym kodem czasowym na początku.
    NowaLiniaZTc,
}

/// Zwraca (separator, tryb) dla kontynuacji wypowiedzi tej samej osoby,
/// na podstawie progów pauz skonfigurowanych przez użytkownika.
pub fn separator_i_tryb(pauza_cs: i64, cfg: &Config) -> (String, Tryb) {
    let prog_bardzo_krotka = (cfg.new_paragraph_s * 100.0).round() as i64;
    let prog_krotka = (cfg.medium_pause_s * 100.0).round() as i64;
    let prog_srednia = (cfg.long_pause_s * 100.0).round() as i64;
    let prog_dluga = (cfg.new_timecode_s * 100.0).round() as i64;

    if pauza_cs < prog_bardzo_krotka {
        (String::new(), Tryb::Kontynuacja)
    } else if pauza_cs < prog_krotka {
        (String::new(), Tryb::NowaLinia)
    } else if pauza_cs < prog_srednia {
        (cfg.medium_marker.clone(), Tryb::Kontynuacja)
    } else if pauza_cs < prog_dluga {
        (cfg.long_marker.clone(), Tryb::Kontynuacja)
    } else {
        (cfg.long_marker.clone(), Tryb::NowaLiniaZTc)
    }
}
