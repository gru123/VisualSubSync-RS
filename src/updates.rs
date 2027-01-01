use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};

pub const VERSION: &str = match option_env!("VSS_RELEASE") {
    Some(tag) if !tag.is_empty() => tag,
    _ => "v0.1.0-beta.2",
};
pub const RELEASES: &str = "https://github.com/gru123/VisualSubSync-RS/releases/latest";
const SETUP: &str = "VisualSubSync-RS-windows-x64-setup.exe";
pub static PENDING: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);

pub fn installed() -> bool {
    static INSTALLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *INSTALLED.get_or_init(|| {
        cfg!(all(target_os = "windows", target_arch = "x86_64"))
            && std::env::current_exe()
                .is_ok_and(|exe| exe.with_file_name("VisualSubSyncRS.install").is_file())
    })
}
fn package() -> &'static str {
    if installed() {
        return SETUP;
    }
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "VisualSubSync-RS-windows-x64.zip",
        ("windows", "aarch64") => "VisualSubSync-RS-windows-arm64.zip",
        ("macos", "x86_64") => "VisualSubSync-RS-macos-x64.tar.gz",
        ("macos", "aarch64") => "VisualSubSync-RS-macos-arm64.tar.gz",
        ("linux", "x86_64") if std::env::var_os("FLATPAK_ID").is_some() => {
            "VisualSubSync-RS-linux-x64.flatpak"
        }
        ("linux", "x86_64") => "VisualSubSync-RS-linux-x64.tar.gz",
        ("linux", "aarch64") => "VisualSubSync-RS-linux-arm64.tar.gz",
        _ => "",
    }
}
fn curl() -> Command {
    let program = if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
            .join(r"System32\curl.exe")
    } else {
        PathBuf::from("curl")
    };
    let mut c = vss_dark::audio::command(&program.to_string_lossy());
    c.args([
        "-q",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--proto",
        "=https",
        "--connect-timeout",
        "5",
        "--speed-limit",
        "1",
        "--speed-time",
        "20",
        "-A",
        "VisualSubSync-RS",
    ]);
    c
}
fn newer(tag: &str, current: &str) -> bool {
    let parse = |s: &str| Version::parse(s.trim_start_matches('v'));
    matches!((parse(tag),parse(current)),(Ok(a),Ok(b)) if a.cmp_precedence(&b).is_gt())
}
fn verified(path: &Path, expected: &str) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    use std::io::Read;
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hash.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    hash.finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
        == expected
}
pub struct Release {
    pub tag: String,
    pub file: Option<(PathBuf, String)>,
}
fn compact(tag: &str, body: &str, dir: &Path) -> Option<(PathBuf, String)> {
    let bin = std::env::current_exe().ok()?;
    let stamp = fs::read_to_string(bin.with_file_name("runtime.sha256")).ok()?;
    let line = body
        .lines()
        .find_map(|s| s.strip_prefix("<!-- vss-x64 ")?.strip_suffix(" -->"))?;
    let m: serde_json::Value = serde_json::from_str(line).ok()?;
    if m["runtime"] != stamp || stamp.len() != 64 {
        return None;
    }
    let start = m["offset"].as_u64()?;
    let size = m["size"].as_u64().filter(|n| (1..=268435456).contains(n))?;
    let end = start.checked_add(size - 1)?;
    let hash = m["sha"].as_str()?.to_owned();
    let dest = dir.join("vss-dark.exe");
    if !verified(&dest, &hash) {
        let zip = tempfile::NamedTempFile::new_in(dir).ok()?.into_temp_path();
        let response=curl().args(["--range",&format!("{start}-{end}"),"--max-filesize",&size.to_string(),"--max-time","600","--write-out","%{http_code}","--output"]).arg(&zip)
            .arg(format!("https://github.com/gru123/VisualSubSync-RS/releases/download/{tag}/VisualSubSync-RS-windows-x64.zip")).output().ok()?;
        if !response.status.success()
            || response.stdout != b"206"
            || fs::metadata(&zip).ok()?.len() != size
        {
            return None;
        }
        let mut tmp = tempfile::NamedTempFile::new_in(dir).ok()?;
        use std::io::Read;
        let decoder = flate2::read::DeflateDecoder::new(fs::File::open(&zip).ok()?);
        std::io::copy(&mut decoder.take(512 * 1024 * 1024), &mut tmp).ok()?;
        if !verified(tmp.path(), &hash) {
            return None;
        }
        tmp.persist(&dest).ok()?;
    }
    Some((dest, hash))
}

pub fn begin_check(root: &Path, startup: bool) -> bool {
    let stamp = root.join("last-check");
    if startup
        && fs::metadata(&stamp)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|time| time.elapsed().ok())
            .is_some_and(|age| age.as_secs() < 86400)
    {
        return false;
    }
    // Count failed attempts too. Never poll on a timer or block startup.
    let _ = fs::create_dir_all(root).and_then(|_| fs::write(stamp, b""));
    true
}

#[test]
fn offline_cooldown() {
    let dir = tempfile::tempdir().unwrap();
    assert!(begin_check(dir.path(), true));
    assert!(!begin_check(dir.path(), true));
    assert!(begin_check(dir.path(), false));
    assert!(!begin_check(dir.path(), true));
}

pub fn check(download: bool, root: PathBuf) -> Result<Option<Release>, String> {
    let out = curl()
        .args([
            "--max-time",
            "12",
            "--max-filesize",
            "2097152",
            "https://api.github.com/repos/gru123/VisualSubSync-RS/releases/latest",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let tag = json["tag_name"].as_str().ok_or("GitHub")?;
    if !newer(tag, VERSION) {
        return Ok(None);
    }
    let mut release = Release {
        tag: tag.to_owned(),
        file: None,
    };
    if download {
        let name = package();
        let asset = json["assets"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["name"] == name))
            .ok_or("GitHub asset")?;
        let hash = asset["digest"]
            .as_str()
            .and_then(|h| h.strip_prefix("sha256:"))
            .filter(|h| h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit()))
            .ok_or("SHA-256")?;
        let dir = root.join(tag);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        if name == SETUP {
            release.file = compact(tag, json["body"].as_str().unwrap_or_default(), &dir);
            if release.file.is_some() {
                return Ok(Some(release));
            }
        }
        let dest = dir.join(name);
        if !verified(&dest, hash) {
            let tmp = tempfile::NamedTempFile::new_in(&dir)
                .map_err(|e| e.to_string())?
                .into_temp_path();
            let out = curl()
                .args(["--max-time", "1800", "--output"])
                .arg(&tmp)
                .arg(format!(
                    "https://github.com/gru123/VisualSubSync-RS/releases/download/{tag}/{name}"
                ))
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).into_owned());
            }
            if !verified(&tmp, hash) {
                return Err("SHA-256".into());
            }
            tmp.persist(&dest).map_err(|e| e.to_string())?;
        }
        release.file = Some((dest, hash.into()));
    }
    Ok(Some(release))
}

pub fn on_quit() {
    let Some((file, hash)) = PENDING.lock().unwrap().take() else {
        return;
    };
    if !installed() {
        return;
    }
    let Ok(target) = std::env::current_exe() else {
        return;
    };
    // Pass paths as data. Recheck the staged installer after the editor exits.
    let Ok(win) = std::env::var("SystemRoot") else {
        return;
    };
    let shell = Path::new(&win).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let _=vss_dark::audio::command(&shell.to_string_lossy())
        .env("VSS_TARGET",target).env("VSS_PARENT",std::process::id().to_string()).env("VSS_SETUP",file).env("VSS_HASH",hash)
        .args(["-NoProfile","-NonInteractive","-Command",r#"
            Wait-Process -Id $env:VSS_PARENT -ErrorAction SilentlyContinue
            if ((Get-FileHash -LiteralPath $env:VSS_SETUP -Algorithm SHA256).Hash -eq $env:VSS_HASH) {
                if ([IO.Path]::GetFileName($env:VSS_SETUP) -eq 'vss-dark.exe') {
                    $tmp = $env:VSS_TARGET + '.' + [guid]::NewGuid().ToString() + '.tmp'
                    [IO.File]::Copy($env:VSS_SETUP, $tmp)
                    if ((Get-FileHash -LiteralPath $tmp -Algorithm SHA256).Hash -eq $env:VSS_HASH) {
                        $backup = $tmp + '.bak'
                        [IO.File]::Replace($tmp, $env:VSS_TARGET, $backup)
                        [IO.File]::Delete($backup)
                    }
                } else {
                & $env:VSS_SETUP /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /NORESTARTAPPLICATIONS /LOG
                }
            }
        "#]).spawn();
}

#[test]
fn release_order_and_integrity() {
    assert!(newer("v0.1.0-beta.10", "v0.1.0-beta.9"));
    assert!(newer("v0.1.0", "v0.1.0-beta.10"));
    assert!(!newer("v0.1.0-beta.2", "v0.1.0-beta.2"));
    assert!(!newer("../setup", "v0.1.0"));
    let file = tempfile::NamedTempFile::new().unwrap();
    let hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert!(verified(file.path(), hash));
    fs::write(file.path(), "changed").unwrap();
    assert!(!verified(file.path(), hash));
}
