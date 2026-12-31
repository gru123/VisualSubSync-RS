use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn destination(p: PathBuf) -> PathBuf {
    if p.ends_with("VisualSubSync-RS") {
        p
    } else {
        p.join("VisualSubSync-RS")
    }
}
pub fn read(file: &Path) -> Option<PathBuf> {
    let p: PathBuf = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    p.is_absolute().then_some(p)
}
pub fn check(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir.join("tmp"))?;
    tempfile::NamedTempFile::new_in(dir)?.close()?;
    tempfile::NamedTempFile::new_in(dir.join("tmp"))?.close()
}
pub fn configure(cmd: &mut Command, base: &Path) {
    let tmp = base.join("tmp");
    for key in ["TEMP", "TMP", "TMPDIR"] {
        cmd.env(key, &tmp);
    }
    for (key, sub) in [
        ("PIP_CACHE_DIR", "cache/pip"),
        ("UV_CACHE_DIR", "cache/uv"),
        ("TORCH_HOME", "cache/torch"),
        ("HF_HUB_CACHE", "cache/huggingface/hub"),
        ("HUGGINGFACE_HUB_CACHE", "cache/huggingface/hub"),
        ("HF_XET_CACHE", "cache/huggingface/xet"),
        ("HF_ASSETS_CACHE", "cache/huggingface/assets"),
        ("PYANNOTE_CACHE", "cache/pyannote"),
    ] {
        cmd.env(key, base.join(sub));
    }
}

#[cfg(windows)]
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let folder = dir.ancestors().find(|p| p.is_dir())?;
    let name: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0;
    // The string is NUL terminated and both buffers outlive this call.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            name.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(available)
}
#[cfg(unix)]
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::{ffi::CString, mem::MaybeUninit, os::unix::ffi::OsStrExt};

    let folder = dir.ancestors().find(|p| p.is_dir())?;
    let path = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut stats = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: path is NUL terminated and statvfs initializes stats on success.
    let stats = unsafe {
        if libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) != 0 {
            return None;
        }
        stats.assume_init()
    };
    (stats.f_bavail as u64).checked_mul(stats.f_frsize as u64)
}

#[cfg(not(any(windows, unix)))]
pub fn free_space(_: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(any(windows, unix))]
    fn space_before_creating_destination() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = destination(tmp.path().join("Głosy i modele"));
        assert!(free_space(&dir).is_some());
        assert!(!dir.exists());
    }

    #[test]
    fn separate_storage_and_token() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = destination(tmp.path().join("Głosy i modele"));
        assert_eq!(dir, destination(dir.clone()));
        check(&dir).unwrap();
        let config = tmp.path().join("model-folder.json");
        fs::write(&config, serde_json::to_vec(&dir).unwrap()).unwrap();
        assert_eq!(read(&config), Some(dir.clone()));
        fs::write(&config, br#""relative""#).unwrap();
        assert!(read(&config).is_none());
        let mut program = Command::new("python");
        configure(&mut program, &dir);
        let mut count = 0;
        for (name, value) in program.get_envs() {
            assert!(!matches!(
                name.to_str(),
                Some("HF_HOME" | "HF_TOKEN_PATH" | "HF_TOKEN")
            ));
            assert!(Path::new(value.unwrap()).starts_with(&dir));
            count += 1;
        }
        assert!(count >= 10);
        let file = tmp.path().join("not-a-directory");
        fs::write(&file, b"x").unwrap();
        assert!(check(&file).is_err());
    }
}
