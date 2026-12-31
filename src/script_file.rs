use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const LIMIT: u64 = 1024 * 1024;
pub fn read(path: &Path) -> io::Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        Ok(m) if m.is_file() && m.len() < LIMIT => fs::read_to_string(path).map(Some),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "JS • UTF-8, < 1 MiB",
        )),
    }
}

#[derive(Clone)]
pub struct ScriptFile {
    pub key: String,
    pub path: PathBuf,
    pub original: Option<String>,
    disk: Option<String>,
}
impl ScriptFile {
    pub fn draft(
        root: &Path,
        name: &str,
        bundled: impl Iterator<Item = String>,
    ) -> io::Result<Self> {
        let name = name.trim();
        let stem = name.strip_suffix(".js").unwrap_or(name);
        let filename = format!("{stem}.js");
        let upper = stem.to_ascii_uppercase();
        if stem.is_empty()
            || stem.len() > 120
            || stem.trim() != stem
            || !stem
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
            || matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || matches!(upper.strip_prefix("COM").or_else(|| upper.strip_prefix("LPT")), Some(n) if n.len()==1 && n.as_bytes()[0].is_ascii_digit())
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let path = root.join(&filename);
        if bundled
            .into_iter()
            .any(|key| key.eq_ignore_ascii_case(&filename))
            || path.try_exists()?
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        Ok(Self {
            path,
            key: format!("user/{filename}"),
            original: None,
            disk: None,
        })
    }
    pub fn is_new(&self) -> bool {
        self.original.is_none() && self.disk.is_none()
    }
    pub fn initial_code(&self) -> String {
        if !self.is_new() {
            return self.source().to_owned();
        }
        let name = self.path.file_stem().unwrap().to_string_lossy();
        format!(
            r#"var VSSPlugin = {{
    Name: "{name}",
    Color: 0x4488FF,
    HasError: function(CurrentSub, PreviousSub, NextSub) {{
        return "";
    }}
}};
"#
        )
    }

    pub fn open(root: &Path, key: String, original: Option<String>) -> io::Result<Self> {
        let relative = if original.is_some() {
            key.as_str()
        } else {
            key.strip_prefix("user/").unwrap_or("")
        };
        let file = relative
            .strip_prefix("general/")
            .filter(|_| original.is_some())
            .unwrap_or(relative);
        if !file.ends_with(".js") || file.contains(['/', '\\', ':']) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let path = root.join(relative);
        let disk = read(&path)?;
        if disk.is_none() && original.is_none() {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(Self {
            key,
            path,
            disk,
            original,
        })
    }
    pub fn source(&self) -> &str {
        self.disk.as_ref().or(self.original.as_ref()).unwrap()
    }
    pub fn modified(&self) -> bool {
        self.original.is_some() && self.disk.is_some()
    }
    pub fn save(&mut self, code: &str) -> io::Result<()> {
        if code.len() as u64 >= LIMIT {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "JS • < 1 MiB"));
        }
        if read(&self.path)? != self.disk {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "JS • file changed on disk",
            ));
        }
        if self.original.as_deref() == Some(code) {
            if self.disk.is_some() {
                fs::remove_file(&self.path)?;
                self.disk = None;
            }
        } else {
            fs::create_dir_all(self.path.parent().unwrap())?;
            if self.is_new() {
                use std::io::Write;
                let mut tmp = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
                tmp.write_all(code.as_bytes())?;
                tmp.persist_noclobber(&self.path).map_err(|e| e.error)?;
            } else {
                super::preferences::write(&self.path, code.as_bytes())?;
            }
            self.disk = Some(code.to_owned());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_script() {
        let dir = tempfile::tempdir().unwrap();
        let draft =
            |name: &str| ScriptFile::draft(dir.path(), name, ["case.js".to_owned()].into_iter());
        for bad in [
            "", ".js", "../x", "CON", "LPT1.js", "Case.js", "x:y", "abc.txt",
        ] {
            assert!(draft(bad).is_err());
        }
        let mut first = draft("Mój skrypt").unwrap();
        let mut other = draft("Mój skrypt.js").unwrap();
        assert_eq!(first.key, "user/Mój skrypt.js");
        assert!(!first.path.exists());
        let code = first.initial_code();
        first.save(&code).unwrap();
        assert!(!first.is_new());
        assert!(other.save("overwrite").is_err());
        assert!(draft("Mój skrypt").is_err());
        assert_eq!(read(&first.path).unwrap().unwrap(), code);
    }
    #[test]
    fn override_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        for key in ["case.js", "general/test.js"] {
            let open = || ScriptFile::open(dir.path(), key.into(), Some("stock".into())).unwrap();
            let mut first = open();
            let mut stale = open();
            first.save("custom").unwrap();
            assert!(open().modified());
            assert_eq!(open().source(), "custom");
            assert!(stale.save("conflict").is_err());
            first.save("stock").unwrap();
            assert!(!open().modified());
            assert_eq!(open().source(), "stock");
        }
        assert!(ScriptFile::open(dir.path(), "user/../test.js".into(), None).is_err());
    }
}
