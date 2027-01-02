use super::*;
#[path = "model_paths.rs"]
mod paths;
use paths::check;
use std::{cell::RefCell, rc::Rc, sync::OnceLock};

// Pin the root for the lifetime of a session so a running job never switches
// directories halfway through an install. First confirmation initializes it.
static ROOT: OnceLock<PathBuf> = OnceLock::new();
fn config() -> PathBuf {
    speakers::home().join("model-folder.json")
}
fn saved() -> Option<PathBuf> {
    paths::read(&config())
}
fn active() -> Option<&'static PathBuf> {
    if ROOT.get().is_none()
        && let Some(p) = saved()
    {
        let _ = ROOT.set(p);
    }
    ROOT.get()
}
pub fn root() -> PathBuf {
    active().cloned().unwrap_or_else(speakers::home)
}
pub fn tempdir() -> std::io::Result<tempfile::TempDir> {
    let dir = root().join("tmp");
    fs::create_dir_all(&dir)?;
    tempfile::tempdir_in(dir)
}
pub fn configure(cmd: &mut Command) {
    let base = root();
    paths::configure(cmd, &base);
}

type Resume = Rc<dyn Fn(&mut Window, &mut App)>;
pub fn ensure(
    w: &mut Window,
    cx: &mut Context<Editor>,
    resume: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> bool {
    if let Some(dir) = active()
        && check(dir).is_ok()
    {
        return true;
    }
    let view = cx.weak_entity();
    choose(
        w,
        cx,
        Some(Rc::new(move |w, cx| {
            let _ = view.update(cx, |v, cx| {
                resume(v, w, cx);
                cx.notify()
            });
        })),
    );
    false
}
pub fn settings(w: &mut Window, cx: &mut App) {
    choose(w, cx, None);
}
pub fn configured() -> PathBuf {
    saved().unwrap_or_else(root)
}
fn choose(w: &mut Window, cx: &mut App, resume: Option<Resume>) {
    let folder = Rc::new(RefCell::new(configured()));
    let space = Rc::new(std::cell::Cell::new(paths::free_space(&folder.borrow())));
    let error = Rc::new(RefCell::new(String::new()));
    let unavailable = active().is_some_and(|p| check(p).is_err());
    w.open_dialog(cx,move|d,_,cx|{
        let path=folder.borrow().clone();
        let change=folder.clone();
        let reset=folder.clone();
        let save=folder.clone();
        let resume=resume.clone();
        let failure=error.clone();
        let refresh=space.clone();
        let default_space=space.clone();
        let restart=active().is_some_and(|p|p!=&path);
        d.centered().w(px(620.)).title(commands::centered(tr("models_and_add_ons_folder")))
            .child(div().whitespace_normal().child(tr("choose_a_private_folder_with_several_gb_free")))
            .child(div().whitespace_normal().child(tr("models_python_dependencies_and_temporary_files_will_go")))
            .when(unavailable,|d|d.child(div().text_color(cx.theme().warning).child(tr("folder_unavailable_reconnect_the_drive_or_select_another"))))
            .child(div().whitespace_normal().child(path.display().to_string()))
            .when_some(space.get(),|d,n|d.child(format!("{} {:.1} GiB",tr("free_space"),n as f64/1073741824.)))
            .child(bar().child(ui_button("choose-models",cx).primary().label(tr("choose_folder")).on_click(move|_,w,cx|{
                let change=change.clone();
                let refresh=refresh.clone();
                w.spawn(cx,async move|cx|{
                    if let Some(f)=rfd::AsyncFileDialog::new().pick_folder().await{
                        let p=f.path().to_owned();
                        *change.borrow_mut()=paths::destination(p);
                        refresh.set(paths::free_space(&change.borrow()));
                        let _=cx.update(|w,_|w.refresh());
                    }
                }).detach();
            })).child(ui_button("default-models",cx).label(tr("default")).on_click(move|_,w,_|{*reset.borrow_mut()=speakers::home();default_space.set(paths::free_space(&reset.borrow()));w.refresh()})))
            .when(restart,|d|d.child(div().whitespace_normal().child(tr("changes_take_effect_on_restart_existing_files_stay"))))
            .when(!error.borrow().is_empty(),|d|d.child(div().text_color(cx.theme().warning).child(error.borrow().clone())).child(controls::copy_message("copy-storage-error", error.borrow().clone(), cx)))
            .footer(commands::footer(if restart{tr("save")}else{tr("use_folder")},Some(tr("cancel")),cx))
            .on_ok(move|_,w,cx|{
                let dir=save.borrow().clone();
                let result=check(&dir).and_then(|_|fs::create_dir_all(speakers::home()))
                    .and_then(|_|preferences::write(&config(),&serde_json::to_vec(&dir)?));
                if let Err(e)=result{*failure.borrow_mut()=e.to_string();w.refresh();return false}
                let _=ROOT.set(dir);
                if !restart && let Some(f)=resume.clone(){w.defer(cx,move|w,cx|f(w,cx));}
                true
            })
    });
}
