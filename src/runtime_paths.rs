use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;

pub fn home() -> PathBuf {
    let env = |key| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = if cfg!(windows) {
        env("LOCALAPPDATA").or_else(|| env("USERPROFILE").map(|p| p.join("AppData/Local")))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|p| p.join("Library/Application Support"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|p| p.join(".local/share")))
    };
    base.unwrap_or_else(std::env::temp_dir)
        .join("VisualSubSync-RS")
}
pub fn interpreter(dir: &Path) -> PathBuf {
    dir.join(if cfg!(windows) {
        "Scripts/python.exe"
    } else {
        "bin/python"
    })
}
#[cfg(unix)]
pub fn create_env(home: &Path, dir: &Path, mut run: impl FnMut(&mut Command) -> bool) -> bool {
    // Do not install packages into a system interpreter. Prefer a local
    // compatible Python; uv can provision one if the OS does not ship it.
    for name in ["python3.11", "python3.12", "python3"] {
        if run(Command::new(name).args(["-I","-c","import sys,venv;sys.exit(0 if sys.version_info[:2] in ((3,11),(3,12)) and sys.maxsize>2**32 else 1)"]))
            && run(Command::new(name).args(["-I","-m","venv"]).arg(dir)){
            return true
        }
    }
    run(Command::new("uv")
        .env("UV_PYTHON_INSTALL_DIR", home.join("python"))
        .args([
            "--no-config",
            "venv",
            "--managed-python",
            "--python",
            "3.11",
            "--seed",
        ])
        .arg(dir))
}

#[cfg(all(test, unix))]
#[test]
fn isolated_env() {
    let base = tempfile::tempdir().unwrap();
    let dir = base.path().join("Głos test");
    assert!(create_env(base.path(), &dir, |c| c
        .status()
        .is_ok_and(|s| s.success())));
    assert!(
        Command::new(interpreter(&dir))
            .args([
                "-I",
                "-c",
                "import sys,pip;assert sys.prefix!=sys.base_prefix"
            ])
            .status()
            .unwrap()
            .success()
    );
}
