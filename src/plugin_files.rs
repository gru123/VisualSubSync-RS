use crate::script_file;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub type Scripts = BTreeMap<String, String>;
const CHECKS: &[&str] = &[
    "anti_blink.js",
    "case.js",
    "common_errors.js",
    "dialog.js",
    "duration.js",
    "filter_inside.js",
    "flashing.js",
    "general/action_frame_adjustment.js",
    "general/action_itasa.js",
    "general/action_nixxo.js",
    "general/action_resync.js",
    "general/action_split_at_cursor.js",
    "general/action_text_tools.js",
    "general/action_extend.js",
    "general/action_move_to_audio_cursor.js",
    "general/action_quick_stats.js",
    "greek_typo.js",
    "itasa_typos_kickaha.js",
    "itasa_zplit_kickaha.js",
    "line.js",
    "overlapping.js",
    "safe_merge.js",
    "scene_change.js",
    "series_of_fast_subtitles.js",
    "series_of_scene_changes.js",
    "speed.js",
    "spelling_common_errors_french.js",
    "sticky_blank.js",
    "style_french.js",
    "tag.js",
    "too_long_line.js",
    "too_many_lines.js",
    "tu_vous_french.js",
    "typography.js",
    "un-closed_tags.js",
    "vo_timing.js",
];
const LIBRARIES: &[&str] = &["common.js", "tools.js", "itasa.js", "difflib.js"];

#[derive(Default)]
pub struct Bundle {
    pub checks: Scripts,
    pub libraries: Scripts,
}

fn read(root: &Path, names: &[&str]) -> Scripts {
    names
        .iter()
        .filter_map(|&name| {
            let path = root.join(name);
            match script_file::read(&path) {
                Ok(Some(text)) => Some((name.to_owned(), text)),
                _ => {
                    eprintln!("Unavailable JS plugin: {}", path.display());
                    None
                }
            }
        })
        .collect()
}

fn load(root: &Path) -> Bundle {
    Bundle {
        checks: read(root, CHECKS),
        libraries: read(&root.join("common"), LIBRARIES),
    }
}

fn cargo_profile(out: &Path) -> Option<&Path> {
    out.ancestors()
        .take(5)
        .find(|p| p.ends_with("build"))?
        .parent()
}

fn roots(exe: &Path, out: Option<&Path>, checkout: &Path) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    let mut paths = vec![dir.join("jsplugin")];
    // On Windows canonicalize may add the verbatim path prefix. Normalize both sides.
    if let Some(profile) = out.and_then(cargo_profile)
        && let (Ok(profile), Ok(actual)) = (profile.canonicalize(), dir.canonicalize())
        && profile == actual
    {
        paths.push(checkout.join("jsplugin"));
    }
    // Release packages also ship the original sources with their notices.
    paths.push(dir.join("licenses/jsplugin"));
    paths
}

fn load_from(paths: Vec<PathBuf>) -> Bundle {
    let mut result = Bundle::default();
    for root in paths.into_iter().filter(|p| p.is_dir()) {
        let bundle = load(&root);
        for (name, script) in bundle.checks {
            result.checks.entry(name).or_insert(script);
        }
        for (name, script) in bundle.libraries {
            result.libraries.entry(name).or_insert(script);
        }
        if result.checks.len() == CHECKS.len() && result.libraries.len() == LIBRARIES.len() {
            break;
        }
    }
    result
}

pub fn bundle() -> &'static Bundle {
    static DATA: OnceLock<Bundle> = OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .map(|exe| {
                load_from(roots(
                    &exe,
                    option_env!("OUT_DIR").map(Path::new),
                    Path::new(env!("CARGO_MANIFEST_DIR")),
                ))
            })
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cargo_layouts() {
        for out in [
            "debug/build/vss-dark-hash/out",
            "debug/build/vss-dark/hash/out",
        ] {
            assert_eq!(cargo_profile(Path::new(out)), Some(Path::new("debug")));
        }
    }

    #[test]
    fn shipped_scripts() {
        let data = load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("jsplugin"));
        assert_eq!(data.checks.len(), 36);
        assert_eq!(data.libraries.len(), 4);
        assert!(data.checks.contains_key("general/action_extend.js"));
    }
    #[test]
    fn cargo_and_packaged_fallbacks() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("debug");
        let out = profile.join("build/vss/hash/out");
        let local = profile.join("jsplugin");
        std::fs::create_dir_all(&local).unwrap();
        std::fs::write(local.join("case.js"), "custom").unwrap();
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
        let exe = profile.join("vss-dark");
        let data = load_from(roots(&exe, Some(&out), checkout));
        assert_eq!(data.checks.len(), CHECKS.len());
        assert_eq!(data.libraries.len(), LIBRARIES.len());
        assert_eq!(data.checks["case.js"], "custom");
        let standalone = tmp.path().join("vss-dark");
        let paths = roots(&standalone, Some(&out), checkout);
        assert!(load_from(paths.clone()).checks.is_empty());
        let backup = tmp.path().join("licenses/jsplugin");
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::write(backup.join("case.js"), "backup").unwrap();
        assert_eq!(load_from(paths).checks["case.js"], "backup");
    }
}
