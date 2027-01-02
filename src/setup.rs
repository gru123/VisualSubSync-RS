use super::*;
use std::io::Write;
use std::process::Stdio;
use std::sync::Mutex;

// Setup and background jobs share the managed Python installation.
static INSTALL: Mutex<()> = Mutex::new(());
fn execute(cmd: &mut Command, token: Option<&str>) -> Result<(), String> {
    run(cmd, token, None).and_then(|code| {
        if code == 0 {
            Ok(())
        } else {
            Err("Operation failed".into())
        }
    })
}
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
type Job = (AtomicBool, Mutex<String>);
fn run(
    cmd: &mut Command,
    token: Option<&str>,
    watch: Option<(&Job, Option<&std::path::Path>)>,
) -> Result<i32, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    if watch.is_some_and(|(job, _)| job.0.load(Ordering::Relaxed)) {
        return Err("installation_cancelled".into());
    }
    model_store::configure(cmd);
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(t) = token {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(t.as_bytes())
            .map_err(|e| e.to_string())?
    }
    drop(child.stdin.take());
    if let Some((job, path)) = watch {
        loop {
            if job.0.load(Ordering::Relaxed) {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let taskkill =
                        PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot is missing")?)
                            .join(r"System32\taskkill.exe");
                    let _ = Command::new(taskkill)
                        .creation_flags(0x08000000)
                        .args(["/PID", &child.id().to_string(), "/T", "/F"])
                        .status();
                }
                let _ = child.kill();
                break;
            }
            if child.try_wait().map_err(|e| e.to_string())?.is_some() {
                break;
            }
            if let Some(path) = path
                && let Ok(value) = fs::read_to_string(path)
                && !value.is_empty()
            {
                *job.1.lock().unwrap() = value;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }
    Ok(child
        .wait()
        .map_err(|e| e.to_string())?
        .code()
        .unwrap_or(-1))
}
fn compatible(py: &std::path::Path) -> bool {
    py.is_file() && execute(Command::new(py).args(["-I", "-c",
        "import sys; sys.exit(0 if sys.version_info[:2] in ((3,11),(3,12)) and sys.maxsize > 2**32 else 1)"
    ]), None).is_ok()
}

fn ready(py: &std::path::Path) -> bool {
    compatible(py)
        && execute(
            Command::new(py).args([
                "-I",
                "-c",
                "from pyannote.audio import Pipeline; from huggingface_hub import login, get_token",
            ]),
            None,
        )
        .is_ok()
}

fn managed_python(name: &str) -> Result<PathBuf, String> {
    bootstrap(name, None)
}
fn bootstrap(name: &str, job: Option<&Job>) -> Result<PathBuf, String> {
    if cfg!(windows) && !cfg!(target_arch = "x86_64") {
        return Err("automatic_installation_requires_windows_x64".into());
    }
    let home = crate::model_store::root();
    fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let dir = home.join(name);
    let py = runtime_paths::interpreter(&dir);
    if !compatible(&py)
        || execute(
            Command::new(&py).args(["-I", "-m", "pip", "--version"]),
            None,
        )
        .is_err()
    {
        #[cfg(unix)]
        if !runtime_paths::create_env(&home, &dir, |cmd| {
            matches!(run(cmd, None, job.map(|j| (j, None))), Ok(0))
        }) {
            return Err("install_python_3_11_or_3_12_with".into());
        }
        #[cfg(windows)]
        {
            let stage = crate::model_store::tempdir().map_err(|e| e.to_string())?;
            let powershell =
                PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot is missing")?)
                    .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            run(Command::new(powershell)
            .env("VSS_STAGE",stage.path()).env("VSS_ENV",&dir)
            .env("UV_PYTHON_INSTALL_DIR",home.join("python"))
            .args(["-NoProfile","-NonInteractive","-Command",include_str!("../speakers/bootstrap.ps1")]),None,job.map(|j|(j,None))).and_then(|code|if code==0 {Ok(())}else{Err(String::new())})
            .map_err(|_|"could_not_download_or_verify_uv_and_python")?;
        }
    }
    if !compatible(&py) {
        return Err("could_not_start_the_downloaded_python_3_11".into());
    }
    Ok(py)
}

fn pip(py: &std::path::Path, packages: &[&str]) -> Result<(), String> {
    execute(
        Command::new(py)
            .args([
                "-I",
                "-m",
                "pip",
                "install",
                "--no-input",
                "--only-binary=:all:",
            ])
            .args(packages),
        None,
    )
}

fn voxrex_ready(py: &std::path::Path) -> bool {
    execute(Command::new(py).args(["-I", "-c",
        "import sys, numpy, onnxruntime as ort; sys.exit(0 if sys.version_info >= (3,11) and 'DmlExecutionProvider' in ort.get_available_providers() else 1)"
    ]), None).is_ok()
}

pub(super) fn voxrex_python(status: &std::sync::Mutex<String>) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err("voxrex_requires_windows_and_directml".into());
    }
    let _guard = INSTALL.lock().unwrap();
    *status.lock().unwrap() = "VoxRex • checking DirectML".into();
    let local = crate::model_store::root().join("voxrex-env/Scripts/python.exe");
    if local.is_file() && voxrex_ready(&local) {
        return Ok(local);
    }
    let current = speakers::python();
    if current.is_file() && voxrex_ready(&current) {
        return Ok(current);
    }
    *status.lock().unwrap() = "VoxRex • preparing Python 3.11".into();
    let py = managed_python("voxrex-env")?;
    *status.lock().unwrap() = "VoxRex • installing NumPy and ONNX Runtime DirectML".into();
    pip(&py, &["numpy==2.3.5", "onnxruntime-directml==1.24.4"]).map_err(
        |_| "VoxRex • DirectML installation failed. Check PyPI access and free disk space.",
    )?;
    if !voxrex_ready(&py) {
        return Err(
            "VoxRex • DirectML missing after installation. Check Visual C++ x64 and the GPU driver.".into(),
        );
    }
    Ok(py)
}

// Whisper and the RoFormer installer need only the standard library.
pub(super) fn speech_python(status: &Mutex<String>) -> Result<PathBuf, String> {
    let _guard = INSTALL.lock().unwrap();
    let current = speakers::python();
    if compatible(&current) {
        return Ok(current);
    }
    let local = runtime_paths::interpreter(&model_store::root().join("diary-env"));
    if local != current && compatible(&local) {
        return Ok(local);
    }
    *status.lock().unwrap() = "Downloading and setting up Python 3.11 x64".into();
    managed_python("diary-env")
}

pub(super) fn diary_python(status: &Mutex<String>) -> Result<PathBuf, String> {
    *status.lock().unwrap() = "diarization_checking_python_and_pyannote".into();
    let _guard = INSTALL.lock().unwrap();
    let current = speakers::python();
    if ready(&current) {
        return Ok(current);
    }
    *status.lock().unwrap() = "diarization_setting_up_python_3_11_x64".into();
    let py = managed_python("diary-env")?;
    let dir = crate::model_store::root().join("diary-env");
    if py != current && dir.join(".ready").is_file() && ready(&py) {
        return Ok(py);
    }
    *status.lock().unwrap() = "speaker_diarization_checking_access_and_installing_dependencies".into();
    install(&py, "install", "", &Job::default())?;
    Ok(py)
}

fn token_path() -> PathBuf {
    let env = |name| std::env::var_os(name).map(PathBuf::from);
    env("HF_TOKEN_PATH").unwrap_or_else(|| {
        env("HF_HOME")
            .unwrap_or_else(|| {
                env("XDG_CACHE_HOME")
                    .unwrap_or_else(|| {
                        env("USERPROFILE")
                            .or_else(|| env("HOME"))
                            .unwrap_or_default()
                            .join(".cache")
                    })
                    .join("huggingface")
            })
            .join("token")
    })
}
pub(super) fn token_found() -> bool {
    ["HF_TOKEN", "HUGGING_FACE_HUB_TOKEN"]
        .iter()
        .any(|k| std::env::var(k).is_ok_and(|s| !s.trim().is_empty()))
        || token_path()
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
}
fn install(py: &std::path::Path, mode: &str, token: &str, job: &Job) -> Result<(), String> {
    let temp = crate::model_store::tempdir().map_err(|e| e.to_string())?;
    let path = temp.path().join("stage");
    let code = run(
        Command::new(py)
            .args(["-I", "-c", include_str!("../speakers/setup_diary.py")])
            .arg(&path)
            .arg(mode)
            .arg(token_path()),
        Some(token),
        Some((job, Some(&path))),
    )?;
    match code {
        0 => {
            if mode == "install" {
                fs::write(crate::model_store::root().join("diary-env/.ready"), b"1")
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        _ => Err(match code {
            2 => "check_your_read_token_under_tokens",
            3 => "accept_the_community_1_terms_and_grant_the",
            4 => "cannot_reach_hugging_face_check_your_connection",
            5 => "failed_to_install_pyannote_check_pypi_access_and",
            6 => "import_failed_check_the_visual_c_x64_runtime",
            7 => "could_not_load_community_1_check_your_connection",
            8 => "change_or_remove_the_hugging_face_environment_token",
            9 => "could_not_save_your_hugging_face_token",
            _ => "python_failed_to_start",
        }
        .into()),
    }
}
#[derive(Default)]
pub(super) struct State {
    pub(super) known: bool,
    change: bool,
    help: bool,
    done: bool,
    repair: bool,
    job: Arc<Job>,
    error: String,
}
impl State {
    fn refresh(&mut self) {
        self.known = token_found();
        self.repair =
            speakers::python().is_file() || crate::model_store::root().join("diary-env").exists();
    }
}
impl Editor {
    pub(super) fn open_setup(&mut self) {
        self.setup = State::default();
        self.setup.refresh();
        self.prefs.panel = true;
    }
    pub(super) fn clear_token(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.token = cx.new(|cx| InputState::new(w, cx).masked(true).placeholder("hf_…"));
        cx.observe(&self.token, |_, _, cx| cx.notify()).detach();
    }
    fn setup_action(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.prefs.installing || self.jobs[2].is_some() {
            return;
        }
        if !model_store::ensure(w, cx, Self::setup_action) {
            return;
        }
        let token = self.token.read(cx).value().trim().to_owned();
        self.clear_token(w, cx);
        self.prefs.installing = true;
        self.setup.error.clear();
        self.setup.job = Default::default();
        let job = self.setup.job.clone();
        let task = cx.background_executor().spawn(async move {
            let _guard = loop {
                if job.0.load(Ordering::Relaxed) {
                    return Err("installation_cancelled".into());
                }
                match INSTALL.try_lock() {
                    Ok(guard) => break guard,
                    Err(std::sync::TryLockError::Poisoned(err)) => break err.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) => (),
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
            };
            let current = speakers::python();
            if ready(&current) {
                install(&current, "reuse", &token, &job)
            } else {
                if std::env::var_os("VSS_PYTHON").is_some() {
                    return Err("check_the_vss_python_path_and_libraries".into());
                }
                let py = bootstrap("diary-env", Some(&job))?;
                install(&py, "install", &token, &job)
            }
        });
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(250))
                    .await;
                if !matches!(
                    weak.update(cx, |this, cx| {
                        cx.notify();
                        this.prefs.installing
                    }),
                    Ok(true)
                ) {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |this, cx| {
                this.prefs.installing = false;
                let state = &mut this.setup;
                state.refresh();
                state.change = false;
                state.done = result.is_ok();
                if let Err(e) = result {
                    state.error = if state.job.0.load(Ordering::Relaxed) {
                        "installation_cancelled".into()
                    } else {
                        e
                    };
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify()
    }
    pub fn guide_bar(&self, cx: &mut Context<Self>) -> Div {
        bar()
            .px_2()
            .py_1()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("speaker_diarization_2").trim_end_matches('…')),
            )
            .child(div().flex_1())
            .when(self.prefs.installing, |row| {
                row.child(tr("setting_up_2"))
            })
            .when(!self.prefs.panel, |row| row.child(self.profile_menu(cx)))
            .child(
                ui_button("guide", cx)
                    .tooltip(tr("setup_and_help"))
                    .label(if self.prefs.panel {
                        tr("analysis")
                    } else {
                        tr("setup_and_help")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_setup();
                        this.prefs.help_seen = true;
                        this.persist_settings(cx);
                    })),
            )
            .when(!self.prefs.panel, |row| {
                row.child(
                    ui_button("hide-diarization", cx)
                        .label("×")
                        .w(px(32.))
                        .p_0()
                        .tooltip(tr("hide_diarization_toolbar"))
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.toggle_voices(w, cx);
                            if !this.voices.open {
                                w.focus(&this.list_focus, cx);
                            }
                        })),
                )
            })
    }
    pub fn setup_panel(&self, cx: &mut Context<Self>) -> Div {
        let link = |label: &'static str, url: &'static str| {
            ui_button(label, cx)
                .tooltip(url)
                .label(tr(label))
                .on_click(move |_, _, cx| cx.open_url(url))
        };
        let s = &self.setup;
        let busy = self.prefs.installing;
        let entry = !s.known || s.change;
        let stage = s.job.1.lock().unwrap().clone();
        let (level, msg) = match stage.as_str() {
            "access" => (1, "checking_community_1_access"),
            "packages" => (1, "installing_pytorch_and_pyannote"),
            "directml" => (1, "installing_directml"),
            "imports" => (1, "checking_pytorch"),
            "torch" => (2, "checking_pyannote"),
            "model" => (3, "downloading_and_checking_community_1"),
            "save" => (4, "saving_token"),
            _ => (0, "preparing_python_3_11"),
        };
        let row = |text, label, url| {
            bar()
                .justify_between()
                .child(tr(text))
                .child(link(label, url))
        };
        let cancel = busy && s.job.0.load(Ordering::Relaxed);
        let start = s.done && self.audio.is_some();
        let primary = ui_button("install-diary", cx)
            .primary()
            .label(tr(if start {
                "start_analysis"
            } else if s.done {
                "done"
            } else if s.repair {
                "check_and_repair"
            } else {
                "set_up"
            }))
            .disabled(
                busy || self.jobs[2].is_some()
                    || (!s.done && entry && self.token.read(cx).value().trim().is_empty()),
            )
            .on_click(cx.listener(move |this, _, w, cx| {
                if this.setup.done {
                    this.dismiss(w, cx);
                    if start {
                        this.start_analysis(w, cx)
                    }
                } else {
                    this.setup_action(w, cx)
                }
            }));
        div().flex().flex_col().gap_2().px_2().text_sm()
        .child(tr("one_time_setup_may_download_several_gb_to"))
        .child(row("1_create_a_hugging_face_account_and_verify","sign_up","https://huggingface.co/join"))
        .child(row("2_accept_the_model_terms","Community-1 ↗","https://huggingface.co/pyannote/speaker-diarization-community-1"))
        .child(row("3_create_a_token_with_read_access","Tokens ↗","https://huggingface.co/settings/tokens"))
        .child(bar().child(tr("4_hugging_face_token")).child(div().flex_1())
        .when_else(entry&&!busy,|d|d.child(div().w(px(315.)).child(Input::new(&self.token).mask_toggle().id("hf-token"))),
        |d|d.child(tr(if busy{"setting_up"}else{"token_found"})))
        .when(s.known&&!busy&&!s.done,|d|d.child(ui_button("change-token",cx).label(tr(if entry{"use_saved_token"}else{"change_token"})).on_click(cx.listener(|this,_,w,cx|{
            this.setup.change=!this.setup.change;
            this.clear_token(w,cx);
            cx.notify()
        })))))
        .child(tr("hugging_face_stores_the_token_locally"))
        .child(bar().justify_between().children(["Python","PyTorch","pyannote","Community-1"].into_iter().enumerate().map(|(i,name)|{
            let ok=s.done||i<level;
            div().child(if ok{"✓ "}else{"○ "}).child(name)
        })))
        .child(bar().child(ui_button("setup-help",cx).label(tr(if s.help{"how_to_use_diarization"}else{"how_to_use_diarization_2"})).on_click(cx.listener(|this,_,_,cx|{this.setup.help=!this.setup.help;cx.notify()}))))
        .when(s.help,|d|d.child(div().whitespace_normal().child(tr("3_choose_a_range_and_click_analyze_select").trim_start_matches("3. "))))
        .child(div().whitespace_normal().child(if !s.error.is_empty(){i18n::translate(&s.error).to_owned()}else{tr(if cancel{"cancelling"}else if busy{msg}else if s.done{"community_1_is_ready"}else{"model_access_will_be_checked_before_downloading_libraries"}).to_owned()}))
        .child(bar().justify_end()
            .when(!s.error.is_empty(), |row| row.child(controls::copy_message("copy-setup-error", i18n::translate(&s.error).to_owned(), cx)))
            .when(!s.done,|d|d.child(ui_button("guide",cx).label(tr("cancel")).disabled(cancel).on_click(cx.listener(|this,_,w,cx|{
            if this.prefs.installing{this.setup.job.0.store(true,Ordering::Relaxed);cx.notify()}else{this.dismiss(w,cx)}
        })))).child(primary))
    }
}

// Isolate transformers from pyannote's pinned torch and hub versions.
pub(super) fn voice_python(job: &(AtomicBool, Mutex<String>)) -> Result<PathBuf, String> {
    let _guard = INSTALL.lock().unwrap();
    let py = bootstrap("voice-test-env", Some(job))?;
    let probe = "import torch, numpy, safetensors; from transformers import Wav2Vec2FeatureExtractor,Wav2Vec2Model,Wav2Vec2PreTrainedModel";
    if execute(Command::new(&py).args(["-I", "-c", probe]), None).is_err() {
        *job.1.lock().unwrap() = "PyTorch · Transformers · NumPy".into();
        let code = run(
            Command::new(&py).args([
                "-I",
                "-m",
                "pip",
                "install",
                "--no-input",
                "--only-binary=:all:",
                "torch==2.8.0",
                "transformers==4.57.3",
                "numpy==2.2.6",
                "safetensors==0.6.2",
            ]),
            None,
            Some((job, None)),
        )?;
        if code != 0 || execute(Command::new(&py).args(["-I", "-c", probe]), None).is_err() {
            return Err("PyTorch / Transformers · PyPI · Visual C++ x64".into());
        }
    }
    Ok(py)
}
