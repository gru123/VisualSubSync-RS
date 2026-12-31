//! Disk work for a manual save. Never access a live editor from the worker.
use super::{preferences, web};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub(super) const REFERENCE: &str =
    "This is a reference file. Choose a different name for the translation.";
const EXISTS: &str =
    "File already exists. Select its full name including the extension to confirm replacement.";

fn protect(path: &Path, references: &[PathBuf]) -> Result<(), String> {
    if references.is_empty() {
        return Ok(());
    }
    let resolved = path.canonicalize().ok();
    if references.iter().any(|r| {
        r == path
            || resolved
                .as_ref()
                .is_some_and(|p| r.canonicalize().as_ref().ok() == Some(p))
    }) {
        return Err(REFERENCE.into());
    }
    Ok(())
}

pub(super) fn save(
    path: &Path,
    data: &str,
    backup: bool,
    inferred: bool,
    references: &[PathBuf],
) -> Result<(), String> {
    protect(path, references)?;
    if inferred {
        // The user did not confirm replacement of the name with the added extension.
        let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))
            .map_err(|e| e.to_string())?;
        file.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
        file.persist_noclobber(path).map_err(|e| {
            if e.error.kind() == std::io::ErrorKind::AlreadyExists {
                EXISTS.to_owned()
            } else {
                e.to_string()
            }
        })?;
        return Ok(());
    }
    let web_ext = web::extension(path).filter(|ext| web::WEB.contains(ext));
    if (backup || web_ext.is_some()) && path.try_exists().map_err(|e| e.to_string())? {
        let original = fs::read(path).map_err(|e| e.to_string())?;
        if let Some(ext) = web_ext
            && web::rich(
                ext,
                std::str::from_utf8(&original).map_err(|e| e.to_string())?,
            )
        {
            return Err("advanced_formatting_use_save_as_and_choose_a".into());
        }
        if backup {
            let mut name = path.as_os_str().to_owned();
            name.push(".bak");
            let copy = Path::new(&name);
            protect(copy, references)?;
            preferences::write(copy, &original).map_err(|e| e.to_string())?;
        }
    }
    preferences::write(path, data.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::{fs, save};
    #[test]
    fn backup_before_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.srt");
        let copy = dir.path().join("test.srt.bak");
        save(&path, "old", true, false, &[]).unwrap();
        assert!(!copy.exists());
        fs::create_dir(&copy).unwrap();
        assert!(save(&path, "new", true, false, &[]).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        fs::remove_dir(&copy).unwrap();
        save(&path, "new", true, false, &[]).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), b"old");
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }
    #[test]
    fn never_replace_unconfirmed_or_protected_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.srt");
        save(&path, "old", false, true, &[]).unwrap();
        assert!(save(&path, "new", false, true, &[]).is_err());
        assert!(save(&path, "new", true, false, std::slice::from_ref(&path)).is_err());
        assert_eq!(fs::read(path).unwrap(), b"old");
        let vtt = dir.path().join("test.vtt");
        let rich = "WEBVTT\n\nSTYLE\n::cue {color:red}\n";
        fs::write(&vtt, rich).unwrap();
        assert!(save(&vtt, "new", true, false, &[]).is_err());
        assert_eq!(fs::read_to_string(vtt).unwrap(), rich);
    }
}
