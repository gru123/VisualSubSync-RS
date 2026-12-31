use crate::{Editor, hunspell::Hunspell, metrics, preferences, speakers, tr};
use gpui_kit::{App, Context, SharedString, component::input::SpellChecker};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    fs,
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
};
use symspell_rs::{SymSpell, Verbosity};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LO: &str = "https://raw.githubusercontent.com/LibreOffice/dictionaries/79195b017e6d70151337856c59e7d13d311d6630";
const FREQ: &str = "https://raw.githubusercontent.com/hermitdave/FrequencyWords/525f9b560de45753a5ea01069454e72e9aa541c6/content/2018";

fn fetch(dir: &Path, source: &str, name: &str, hash: &str) -> Result<PathBuf> {
    let path = dir.join(name);
    let valid = |data: &[u8]| {
        Sha256::digest(data)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
            == hash
    };
    if fs::read(&path).is_ok_and(|data| valid(&data)) {
        return Ok(path);
    }
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let response = vss_dark::audio::command(curl)
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--proto",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "60",
            "--max-filesize",
            "40000000",
        ])
        .arg(format!("{source}/{name}"))
        .output()?;
    if !response.status.success() {
        return Err(format!("{name}: {}", String::from_utf8_lossy(&response.stderr)).into());
    }
    if !valid(&response.stdout) {
        return Err(format!("SHA-256: {name}").into());
    }
    preferences::write(&path, &response.stdout)?;
    Ok(path)
}

struct Checker {
    check_square: bool,
    hun: Hunspell,
    sym: Option<SymSpell>,
    personal: PathBuf,
    learned: RefCell<BTreeSet<String>>,
}

#[derive(Clone, Copy)]
pub struct Dictionary {
    pub polish: &'static str,
    pub name: &'static str,
    pub code: &'static str,
    path: &'static str,
    aff: &'static str,
    dic: &'static str,
    lang: &'static str,
    freq: &'static str,
}
impl Default for Dictionary {
    fn default() -> Self {
        find("pl_PL").unwrap()
    }
}
impl Dictionary {
    pub fn has_frequency(self) -> bool {
        self.lang != "-"
    }
}
pub fn catalog() -> impl Iterator<Item = Dictionary> {
    include_str!("dictionaries.tsv").lines().map(|line| {
        let mut fields = line.split('\t');
        let mut next = || fields.next().unwrap();
        let name = next();
        let path = next();
        Dictionary {
            name,
            path,
            code: path.rsplit('/').next().unwrap(),
            aff: next(),
            dic: next(),
            lang: next(),
            freq: next(),
            polish: next(),
        }
    })
}
pub fn find(value: &str) -> Option<Dictionary> {
    let file = value.rsplit(['/', '\\']).next()?;
    let key = file.strip_suffix(".dic").unwrap_or(file);
    catalog().find(|d| {
        d.code.eq_ignore_ascii_case(key)
            || d.code.trim_end_matches("_frami").eq_ignore_ascii_case(key)
    })
}
fn frequency(dir: &Path, d: Dictionary) -> Result<SymSpell> {
    let file = fetch(
        dir,
        &format!("{FREQ}/{}", d.lang),
        &format!("{}_50k.txt", d.lang),
        d.freq,
    )?;
    let mut sym = SymSpell::new(1, None, 7, 1);
    sym.load_dictionary(&file, 0, 1, " ")?;
    Ok(sym)
}
fn load(extra: bool, d: Dictionary) -> Result<(Checker, Option<String>)> {
    let dir = speakers::home().join("Dictionaries");
    fs::create_dir_all(&dir)?;
    let source = format!("{LO}/{}", d.path.rsplit_once('/').unwrap().0);
    if d.code == "pl_PL" {
        fetch(
            &dir,
            &source,
            "README_pl_PL.txt",
            "e691ed1e79934293b0cd6996a14af1520ff893c02f920c09ed0c90aa5f0a8abc",
        )?;
    }
    for (ext, hash) in [("aff", d.aff), ("dic", d.dic)] {
        fetch(&dir, &source, &format!("{}.{ext}", d.code), hash)?;
    }
    let hun = Hunspell::open(&dir, d.code)?;
    let personal = dir.join(format!("personal_{}.txt", d.code));
    let learned = RefCell::new(
        fs::read_to_string(&personal)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect(),
    );
    let (sym, warning) = match (extra && d.has_frequency()).then(|| frequency(&dir, d)) {
        Some(Ok(s)) => (Some(s), None),
        Some(Err(e)) => (None, Some(format!("SymSpell • {e}"))),
        None => (None, None),
    };
    Ok((
        Checker {
            check_square: false,
            hun,
            sym,
            personal,
            learned,
        },
        warning,
    ))
}

fn words(text: &str, check_square: bool, mut check: impl FnMut(Range<usize>)) {
    let mut skip = metrics::ignored(text, if check_square { 4 } else { 1 | 4 })
        .into_iter()
        .peekable();
    static WORD: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\p{L}[\p{L}\p{M}]*(?:['’]\p{L}[\p{L}\p{M}]*)*").unwrap()
    });
    for m in WORD.find_iter(text) {
        while skip.peek().is_some_and(|r| r.end <= m.start()) {
            skip.next();
        }
        if !skip.peek().is_some_and(|r| r.contains(&m.start())) {
            check(m.range());
        }
    }
}

impl SpellChecker for Checker {
    fn misspelled_words(&self, text: &str, _: &App) -> Vec<Range<usize>> {
        let mut errors = vec![];
        words(text, self.check_square, |r| {
            let word = &text[r.clone()];
            if !self.learned.borrow().contains(word) && !self.hun.accepts(word) {
                errors.push(r)
            }
        });
        errors
    }
    fn guesses(&self, word: &str, _: &App) -> Vec<SharedString> {
        let mut out = self.hun.guesses(word);
        if let Some(sym) = &self.sym {
            let mut insert = out.len().min(1);
            for s in sym.lookup(word, Verbosity::All, 1, &None, Some(6), true) {
                if s.distance != 0 && !out.contains(&s.term) && self.hun.accepts(&s.term) {
                    out.insert(insert, s.term);
                    insert += 1;
                }
            }
        }
        out.into_iter().take(8).map(SharedString::from).collect()
    }
    fn learn(&self, word: &str, _: &mut App) {
        let mut set = self.learned.borrow_mut();
        set.insert(word.to_owned());
        let data = set.iter().cloned().collect::<Vec<_>>().join("\n");
        let _ = preferences::write(&self.personal, data.as_bytes());
    }
}

impl Editor {
    pub fn load_spelling(&mut self, cx: &mut Context<Self>) {
        self.nav.spell_generation += 1;
        let generation = self.nav.spell_generation;
        self.text
            .update(cx, |field, cx| field.set_spell_checker(None, cx));
        let loading = tr("loading_dictionary");
        if !self.prefs.spell {
            if self.message == loading {
                self.message.clear();
            }
            return;
        }
        self.message = loading.into();
        let extra = self.prefs.symspell;
        let dictionary = self.prefs.dictionary;
        let task = cx
            .background_executor()
            .spawn(async move { load(extra, dictionary).map_err(|e| e.to_string()) });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |this, cx| {
                if this.nav.spell_generation != generation {
                    return;
                }
                match result {
                    Ok((mut checker, warning)) => {
                        checker.check_square = this.prefs.check_square;
                        this.text.update(cx, |field, cx| {
                            field.set_spell_checker(Some(Rc::new(checker)), cx)
                        });
                        if let Some(w) = warning {
                            this.message = w;
                        } else if this.message == loading {
                            this.message.clear();
                        }
                    }
                    Err(e) => {
                        this.prefs.spell = false;
                        this.persist_settings(cx);
                        this.message = format!("{} • {e}", tr("dictionary_error"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn dictionary_catalog() {
        let all = super::catalog().collect::<Vec<_>>();
        for d in &all {
            assert_eq!(super::find(d.code).unwrap().path, d.path);
            assert_eq!((d.aff.len(), d.dic.len()), (64, 64));
            if d.has_frequency() {
                assert_eq!(d.freq.len(), 64);
            }
        }
        assert_eq!(
            super::find(r"C:\dict\de_DE.dic").unwrap().code,
            "de_DE_frami"
        );
        assert!(super::find("unknown.dic").is_none());
    }
    #[test]
    fn utf8_offsets_ignore_tags() {
        let text = r"{\an8}Żółć… [żułć <b>ż</b>] <i>Łódź</i> — już!";
        let mut found = vec![];
        super::words(text, false, |r| found.push(&text[r]));
        assert_eq!(found, ["Żółć", "Łódź", "już"]);
        found.clear();
        super::words(text, true, |r| found.push(&text[r]));
        assert_eq!(found, ["Żółć", "żułć", "ż", "Łódź", "już"]);
    }
}
