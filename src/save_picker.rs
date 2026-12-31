use super::*;
type Filters = Vec<(&'static str, Vec<&'static str>)>;

#[cfg(windows)]
fn choose(owner: isize, name: PathBuf, filters: Filters) -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut pairs = String::new();
    for (label, ext) in &filters {
        let mask = format!("*.{}", ext.join(";*."));
        pairs.push_str(&format!("{label} ({mask})\0{mask}\0"));
    }
    let filter: Vec<_> = pairs.encode_utf16().chain([0]).collect();
    let mut file = vec![0u16; 32768];
    for (slot, ch) in file
        .iter_mut()
        .take(32767)
        .zip(name.as_os_str().encode_wide())
    {
        *slot = ch;
    }
    let ext: Vec<_> = filters[0].1[0].encode_utf16().chain([0]).collect();
    // Leave OFN_OVERWRITEPROMPT off. Confirm the final path in GPUI.
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
        ..unsafe { std::mem::zeroed() }
    };
    // All buffers stay alive for the synchronous dialog call.
    if unsafe { GetSaveFileNameW(&mut ofn) } == 0 {
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            Ok(None)
        } else {
            Err(format!("GetSaveFileNameW • {code:#x}"))
        };
    }
    let n = file.iter().position(|&x| x == 0).unwrap_or(file.len());
    let mut path = PathBuf::from(std::ffi::OsString::from_wide(&file[..n]));
    let selected = &filters[ofn.nFilterIndex.saturating_sub(1) as usize].1;
    if path.extension().is_none()
        || (ofn.nFilterIndex != 1
            && path.extension() == name.extension()
            && !selected
                .iter()
                .any(|e| path.extension().is_some_and(|x| x.eq_ignore_ascii_case(e))))
    {
        path.set_extension(selected[0]);
    }
    Ok(Some(path))
}

impl Editor {
    pub(super) fn pick_output(
        &mut self,
        name: PathBuf,
        filters: Filters,
        w: &mut Window,
        cx: &mut Context<Self>,
        save: impl Fn(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
    ) {
        #[cfg(windows)]
        let task = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let owner = match HasWindowHandle::window_handle(w).ok().map(|h| h.as_raw()) {
                Some(RawWindowHandle::Win32(p)) => p.hwnd.get(),
                _ => 0,
            };
            cx.background_executor()
                .spawn(async move { choose(owner, name, filters) })
        };
        #[cfg(not(windows))]
        let task = {
            let mut picker = AsyncFileDialog::new().set_parent(w);
            if let Some(dir) = name.parent().filter(|p| !p.as_os_str().is_empty()) {
                picker = picker.set_directory(dir);
            }
            for (label, extensions) in filters {
                picker = picker.add_filter(label, &extensions);
            }
            let picker =
                picker.set_file_name(name.file_name().unwrap_or_default().to_string_lossy());
            async move { Ok::<_, String>(picker.save_file().await.map(|f| f.path().to_owned())) }
        };
        self.dialog = true;
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let result = task.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.dialog = false;
                    cx.notify();
                    let path = match result {
                        Ok(Some(p)) => p,
                        Ok(None) => return,
                        Err(e) => {
                            this.message = e;
                            return;
                        }
                    };
                    if !cfg!(windows) || !path.exists() {
                        save(this, path, w, cx);
                        return;
                    }
                    let view = cx.weak_entity();
                    let save = std::rc::Rc::new(save);
                    w.open_alert_dialog(cx, move |a, _, cx| {
                        let view = view.clone();
                        let save = save.clone();
                        let path = path.clone();
                        a.centered()
                            .confirm()
                            .title(commands::centered(tr("replace_existing_file")))
                            .description(commands::centered(path.display().to_string()))
                            .footer(commands::footer(tr("yes"), Some(tr("no")), cx))
                            .on_ok(move |_, w, cx| {
                                let _ = view.update(cx, |this, cx| save(this, path.clone(), w, cx));
                                true
                            })
                    });
                })
            });
        })
        .detach()
    }
}
