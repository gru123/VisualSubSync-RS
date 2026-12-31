// Only files with names produced by VSS RS, in the chosen directory.
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Recovery,
    Backup,
    Autosave,
    Wave,
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

fn matches_name(kind: Kind, name: &str, media: &str) -> bool {
    let subtitle = |s: &str| {
        s.to_ascii_lowercase().ends_with(".srt") || s.to_ascii_lowercase().ends_with(".ass")
    };
    match kind {
        Kind::Recovery => {
            let Some((id, ext)) = name.rsplit_once('.') else {
                return false;
            };
            matches!(ext, "ass" | "srt") && id.split('-').count() == 3 && id.split('-').all(digits)
        }
        Kind::Backup => name.strip_suffix(".bak").is_some_and(subtitle),
        Kind::Autosave => name
            .strip_suffix(".autosave.srt")
            .or_else(|| name.strip_suffix(".autosave.ass"))
            .is_some_and(subtitle),
        Kind::Wave => {
            let Some(id) = name
                .strip_prefix(media)
                .and_then(|s| s.strip_prefix(".vss-a"))
                .and_then(|s| s.strip_suffix(".peak"))
            else {
                return false;
            };
            let mut parts = id.split('-');
            let (Some(track), Some(mode), Some(hash), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return false;
            };
            digits(track)
                && matches!(mode, "fc" | "all")
                && hash.len() == 16
                && hash.bytes().all(|c| c.is_ascii_hexdigit())
        }
    }
}
#[derive(Clone, PartialEq)]
pub struct File {
    path: PathBuf,
    pub bytes: u64,
    modified: SystemTime,
}
impl File {
    fn inspect(path: &Path) -> Option<Self> {
        let meta = path.symlink_metadata().ok()?;
        if !meta.file_type().is_file() {
            return None;
        }
        Some(Self {
            path: path.to_owned(),
            bytes: meta.len(),
            modified: meta.modified().ok()?,
        })
    }
    pub fn remove(&self) -> bool {
        Self::inspect(&self.path).as_ref() == Some(self) && fs::remove_file(&self.path).is_ok()
    }
}

pub fn scan(dir: &Path, kind: Kind, media: &str, protected: &[PathBuf]) -> io::Result<Vec<File>> {
    let mut files = vec![];
    if !dir.try_exists()? {
        return Ok(files);
    }
    if kind == Kind::Recovery && dir.symlink_metadata()?.file_type().is_symlink() {
        return Ok(files);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry
            .file_name()
            .to_str()
            .is_some_and(|s| matches_name(kind, s, media))
        {
            continue;
        }
        let path = entry.path();
        let Some(file) = File::inspect(&path) else {
            continue;
        };
        let Ok(real) = path.canonicalize() else {
            continue;
        };
        if protected.contains(&real) {
            continue;
        }
        if kind == Kind::Wave {
            let mut magic = [0; 8];
            if fs::File::open(&path)
                .and_then(|mut f| f.read_exact(&mut magic))
                .is_err()
                || &magic != b"VSSRS001"
            {
                continue;
            }
        }
        files.push(file);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_names() {
        assert!(matches_name(Kind::Backup, "film.ass.bak", ""));
        assert!(!matches_name(Kind::Backup, "notes.bak", ""));
        assert!(!matches_name(Kind::Recovery, "film-1-2.ass", ""));
        assert!(matches_name(Kind::Recovery, "123-456-7.srt", ""));
        assert!(matches_name(Kind::Autosave, "film.SRT.autosave.srt", ""));
        assert!(!matches_name(Kind::Autosave, "film.autosave.srt", ""));
        assert!(matches_name(
            Kind::Wave,
            "film.mp4.vss-a1-all-0123456789abcdef.peak",
            "film.mp4"
        ));
    }
}
