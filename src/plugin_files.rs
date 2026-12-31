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

fn location(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let adjacent = dir.join("jsplugin");
    if adjacent.is_dir() {
        return Some(adjacent);
    }
    // Cargo layouts vary below <profile>/build. Only use
    // checkout files when running directly from that build directory.
    if let Some(out) = option_env!("OUT_DIR")
        && let Some(profile) = cargo_profile(Path::new(out))
        && profile.canonicalize().is_ok_and(|p| p == dir)
    {
        return Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("jsplugin"));
    }
    None
}

pub fn bundle() -> &'static Bundle {
    static DATA: OnceLock<Bundle> = OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| location(&exe))
            .map(|root| load(&root))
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
    fn standalone_does_not_search_working_directory() {
        let dir = std::env::temp_dir().join(format!("vss-js-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let exe = dir.join("vss-dark");
        assert_eq!(location(&exe), None);
        std::fs::create_dir(dir.join("jsplugin")).unwrap();
        assert_eq!(location(&exe), Some(dir.join("jsplugin")));
        std::fs::remove_dir(dir.join("jsplugin")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
