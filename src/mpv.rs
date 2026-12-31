// One libmpv client and playback clock per open movie. All blocking client
// calls run on the worker thread, never on GPUI's Win32 message pump.
use libloading::Library;
use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
type Handle = *mut c_void;
type Result<T> = std::result::Result<T, String>;
type Setter = unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> i32;
struct Api {
    init: unsafe extern "C" fn(Handle) -> i32,
    destroy: unsafe extern "C" fn(Handle),
    option: Setter,
    set: Setter,
    get: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_void),
    command: unsafe extern "C" fn(Handle, *const *const c_char) -> i32,
    error: unsafe extern "C" fn(i32) -> *const c_char,
    _lib: Library,
}
struct Client {
    api: Api,
    h: Handle,
}
impl Drop for Client {
    fn drop(&mut self) {
        unsafe { (self.api.destroy)(self.h) }
    }
}
impl Client {
    fn new(wid: isize) -> Result<Self> {
        #[cfg(windows)]
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("libmpv-2.dll");
        #[cfg(not(windows))]
        let path = "libmpv.so.2";
        // SAFETY: libmpv client API v2 C signatures. Keep the library loaded until
        // terminate_destroy completes, and keep the handle local to this thread.
        let c = unsafe {
            let lib = Library::new(path).map_err(|e| e.to_string())?;
            macro_rules! sym {
                ($name:literal) => {
                    *lib.get(concat!("mpv_", $name, "\0").as_bytes())
                        .map_err(|e| e.to_string())?
                };
            }
            let version: unsafe extern "C" fn() -> std::ffi::c_ulong = sym!("client_api_version");
            if version() >> 16 != 2 {
                return Err("libmpv 2 required".into());
            }
            let create: unsafe extern "C" fn() -> Handle = sym!("create");
            let api = Api {
                init: sym!("initialize"),
                destroy: sym!("terminate_destroy"),
                option: sym!("set_option_string"),
                set: sym!("set_property_string"),
                get: sym!("get_property_string"),
                free: sym!("free"),
                command: sym!("command"),
                error: sym!("error_string"),
                _lib: lib,
            };
            let h = create();
            if h.is_null() {
                return Err("mpv_create".into());
            }
            Self { api, h }
        };
        for (key, val) in [
            ("config", "no"),
            ("load-scripts", "no"),
            ("osc", "no"),
            ("input-default-bindings", "no"),
            ("input-vo-keyboard", "no"),
            ("audio-display", "no"),
            ("sub-auto", "no"),
            ("audio-file-auto", "no"),
            ("sub-ass-override", "no"),
            ("keep-open", "always"),
            ("pause", "yes"),
            ("hr-seek", "always"),
            ("video-sync", "audio"),
            ("osd-level", "0"),
            ("idle", "yes"),
            ("sid", "no"),
        ] {
            c.write(c.api.option, key, val)?;
        }
        if wid > 0 {
            for (k, v) in [
                ("vo", "gpu-next"),
                ("gpu-api", "d3d11"),
                ("hwdec", "auto-safe"),
                ("target-prim", "bt.709"),
                ("target-trc", "srgb"),
                ("tone-mapping", "auto"),
            ] {
                c.write(c.api.option, k, v)?;
            }
            c.write(c.api.option, "wid", &wid.to_string())?;
        } else {
            c.write(c.api.option, "vo", "null")?;
            c.write(c.api.option, "ao", "null")?;
        }
        c.check(unsafe { (c.api.init)(c.h) }, "init")?;
        Ok(c)
    }
    fn check(&self, code: i32, key: &str) -> Result<()> {
        if code < 0 {
            let err = unsafe { CStr::from_ptr((self.api.error)(code)) };
            return Err(format!("{key} • {}", err.to_string_lossy()));
        }
        Ok(())
    }
    fn write(&self, call: Setter, key: &str, value: &str) -> Result<()> {
        let k = CString::new(key).unwrap();
        let v = CString::new(value).map_err(|e| e.to_string())?;
        self.check(unsafe { call(self.h, k.as_ptr(), v.as_ptr()) }, key)
    }
    fn set(&self, key: &str, val: &str) -> Result<()> {
        self.write(self.api.set, key, val)
    }
    fn subtitle_scale(&self, percent: u16) -> Result<()> {
        // Scale styled ASS (including positioned lines) without replacing its style.
        let original = percent == 100;
        self.set("sub-ass-override", if original { "no" } else { "scale" })?;
        // Older mpv releases do not expose this optional setting.
        let _ = self.set("sub-scale-signs", if original { "no" } else { "yes" });
        self.set("sub-scale", &(f64::from(percent) / 100.).to_string())
    }
    fn get(&self, key: &str) -> Option<String> {
        let k = CString::new(key).unwrap();
        unsafe {
            let p = (self.api.get)(self.h, k.as_ptr());
            if p.is_null() {
                return None;
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.api.free)(p.cast());
            Some(s)
        }
    }
    fn cmd(&self, args: &[&str]) -> Result<()> {
        let strings = args
            .iter()
            .map(|s| CString::new(*s))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut argv: Vec<_> = strings.iter().map(|s| s.as_ptr()).collect();
        argv.push(std::ptr::null());
        self.check(
            unsafe { (self.api.command)(self.h, argv.as_ptr()) },
            args[0],
        )
    }
    fn open(&self, path: &std::path::Path) -> Result<()> {
        self.cmd(&["loadfile", &path.to_string_lossy(), "replace"])?;
        let now = Instant::now();
        while self.get("time-pos").is_none() {
            if now.elapsed() > Duration::from_secs(10) {
                return Err("unable_to_open_the_video".into());
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
    fn seek(&self, start: u64, end: Option<u64>) -> Result<()> {
        self.set("pause", "yes")?;
        self.set(
            "end",
            &end.filter(|&t| t != u64::MAX)
                .map(seconds)
                .unwrap_or_else(|| "none".into()),
        )?;
        self.cmd(&["seek", &seconds(start), "absolute+exact"])?;
        if end.is_some() {
            self.set("pause", "no")?;
        }
        Ok(())
    }
}
fn seconds(t: u64) -> String {
    format!("{}.{:03}", t / 1000, t % 1000)
}
pub enum Request {
    Mute(bool),
    Speed(u64),
    SubtitleScale(u16),
    Show {
        rate: u64,
        start: u64,
        end: Option<u64>,
        track: Option<usize>,
        external: Option<PathBuf>,
        subs: Option<(String, bool)>,
    },
    Stop,
}
// A sleeping drive can stall mpv. Keep the latest transport command and
// carry subtitle changes forward even across a Stop or an unchanged seek.
#[derive(Default)]
struct Pending {
    subs: Option<(String, bool)>,
    mute: Option<bool>,
    speed: Option<u64>,
    scale: Option<u16>,
    transport: Option<Request>,
}
impl Pending {
    fn push(&mut self, mut request: Request) {
        match &mut request {
            Request::Mute(value) => {
                self.mute = Some(*value);
                return;
            }
            Request::Speed(value) => {
                if let Some(Request::Show { rate, .. }) = &mut self.transport {
                    *rate = *value;
                } else {
                    self.speed = Some(*value);
                }
                return;
            }
            Request::SubtitleScale(n) => {
                self.scale = Some(*n);
                return;
            }
            Request::Show { subs, .. } if subs.is_some() => self.subs = subs.take(),
            _ => {}
        }
        self.speed = None;
        self.transport = Some(request);
    }
    fn take(&mut self) -> Option<Request> {
        let mut request = self.transport.take()?;
        if let Request::Show { subs, .. } = &mut request {
            *subs = self.subs.take();
        }
        Some(request)
    }
}
pub struct Player {
    position: Arc<AtomicU64>,
    tx: mpsc::Sender<Request>,
    pub errors: mpsc::Receiver<String>,
}
impl Player {
    pub fn start(wid: isize, path: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let (send, errors) = mpsc::channel();
        let position = Arc::new(AtomicU64::new(u64::MAX));
        let clock = position.clone();
        thread::spawn(move || {
            if let Err(e) = run(wid, path, rx, clock) {
                let _ = send.send(e);
            }
        });
        Self {
            tx,
            errors,
            position,
        }
    }
    pub fn time(&self) -> Option<u64> {
        let t = self.position.load(Ordering::Relaxed);
        (t != u64::MAX).then_some(t)
    }
    pub fn send(&self, r: Request) {
        let _ = self.tx.send(r);
    }
}
fn run(
    wid: isize,
    path: PathBuf,
    rx: mpsc::Receiver<Request>,
    position: Arc<AtomicU64>,
) -> Result<()> {
    let c = Client::new(wid)?;
    c.open(&path)?;
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut subtitles = None;
    let mut current = None;
    let mut attached = None;
    let mut playing = false;
    let mut pending = Pending::default();
    loop {
        match rx.recv_timeout(Duration::from_millis(if playing { 20 } else { 1000 })) {
            Ok(r) => pending.push(r),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if playing {
                    playing = c.get("pause").as_deref() != Some("yes");
                    let t = if playing {
                        c.get("time-pos")
                            .and_then(|v| v.parse::<f64>().ok())
                            .map(|s| (s * 1000.).round() as u64)
                    } else {
                        None
                    };
                    position.store(t.unwrap_or(u64::MAX), Ordering::Relaxed);
                }
                continue;
            }
        };
        for r in rx.try_iter().take(128) {
            pending.push(r);
        }
        if let Some(muted) = pending.mute.take() {
            c.set("mute", if muted { "yes" } else { "no" })?;
        }
        if let Some(rate) = pending.speed.take() {
            c.set("speed", &(rate as f64 / 100.).to_string())?;
        }
        if let Some(percent) = pending.scale.take() {
            c.subtitle_scale(percent)?;
        }
        let Some(req) = pending.take() else { continue };
        position.store(u64::MAX, Ordering::Relaxed);
        playing = false;
        c.set("pause", "yes")?;
        if let Request::Show {
            rate,
            start,
            end,
            track,
            external,
            subs,
        } = req
        {
            c.set("speed", &(rate as f64 / 100.).to_string())?;
            if attached != external {
                if attached.is_some() {
                    c.cmd(&["audio-remove"])?;
                }
                if let Some(file) = &external {
                    c.cmd(&["audio-add", &file.to_string_lossy(), "select"])?;
                }
                attached = external;
                current = None;
            }
            if attached.is_none() && current != Some(track) {
                c.set(
                    "aid",
                    &track
                        .map(|i| (i + 1).to_string())
                        .unwrap_or_else(|| "no".into()),
                )?;
                current = Some(track);
            }
            if let Some((text, ass)) = subs {
                if subtitles.is_some() {
                    c.cmd(&["sub-remove"])?;
                }
                let file = dir.path().join(if ass {
                    "translation.ass"
                } else {
                    "translation.srt"
                });
                std::fs::write(&file, &text).map_err(|e| e.to_string())?;
                subtitles = None;
                if !text.trim().is_empty() {
                    c.cmd(&["sub-add", &file.to_string_lossy(), "select"])?;
                    subtitles = Some(file);
                }
            }
            c.seek(start, end)?;
            playing = end.is_some();
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn live_controls_preserve_transport() {
        use super::{Pending, Request};
        let mut p = Pending::default();
        p.push(Request::Speed(200));
        p.push(Request::Mute(true));
        assert!(p.take().is_none());
        assert_eq!(p.speed, Some(200));
        p.push(Request::Show {
            start: 42,
            rate: 400,
            end: None,
            track: None,
            external: None,
            subs: None,
        });
        p.push(Request::Speed(800));
        p.push(Request::Mute(false));
        assert_eq!(p.mute, Some(false));
        assert_eq!(p.speed, None);
        assert!(matches!(
            p.take(),
            Some(Request::Show {
                rate: 800,
                start: 42,
                ..
            })
        ));
    }
    #[test]
    fn wake_up_preview() {
        use super::{Pending, Request};
        let show = |start, subs| Request::Show {
            start,
            subs,
            rate: 100,
            end: None,
            track: None,
            external: None,
        };
        let mut p = Pending::default();
        p.push(show(1, Some(("old".into(), true))));
        p.push(Request::Stop);
        assert!(matches!(p.take(), Some(Request::Stop)));
        p.push(show(2, None));
        assert!(matches!(p.take(),Some(Request::Show{subs: Some((s,true)),..}) if s=="old"));
        p.push(show(3, Some(("first".into(), true))));
        p.push(Request::Stop);
        p.push(show(4, Some(("latest".into(), true))));
        p.push(show(5, None));
        p.push(Request::SubtitleScale(60));
        assert_eq!(p.scale, Some(60));
        assert!(
            matches!(p.take(),Some(Request::Show{start:5,subs:Some((s,true)),..}) if s=="latest")
        );
        assert!(p.take().is_none());
    }
    #[test]
    #[ignore = "requires libmpv and ffmpeg"]
    fn exact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.mkv");
        assert!(
            std::process::Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=160x90:r=25:d=5",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=duration=5",
                    "-c:v",
                    "mpeg4",
                    "-c:a",
                    "pcm_s16le"
                ])
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let c = super::Client::new(0).unwrap();
        c.open(&path).unwrap();
        c.set("aid", "1").unwrap();
        let subs = dir.path().join("test.srt");
        std::fs::write(&subs, "1\n00:00:00,100 --> 00:00:04,000\nTest\n").unwrap();
        for _ in 0..2 {
            c.cmd(&["sub-add", &subs.to_string_lossy(), "select"])
                .unwrap();
            assert_ne!(c.get("sid").as_deref(), Some("no"));
            c.cmd(&["sub-remove"]).unwrap();
        }
        let player = super::Player::start(0, path.clone());
        player.send(super::Request::Show {
            rate: 100,
            start: 1000,
            end: Some(2400),
            track: Some(0),
            external: None,
            subs: None,
        });
        let mut positions = vec![];
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(40));
            if let Some(t) = player.time() {
                positions.push(t);
            }
        }
        assert!(positions.len() > 5 && positions[0] < positions[positions.len() - 1]);
        assert!(player.time().is_none());
        for start in [2040, 400, 3000] {
            c.seek(start, None).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(140));
            let pos = || c.get("time-pos").unwrap().parse::<f64>().unwrap() * 1000.;
            assert!((pos() - start as f64).abs() < 42., "{}", pos());
            c.seek(start, Some(start + 400)).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(700));
            assert_eq!(c.get("pause").as_deref(), Some("yes"));
            assert!((pos() - start as f64 - 400.).abs() < 80., "{}", pos());
        }
        c.seek(3100, Some(u64::MAX)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(650));
        assert!(c.get("time-pos").unwrap().parse::<f64>().unwrap() > 3.5);
    }
}
