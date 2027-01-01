use super::*;
use commands::{centered, footer};

impl Editor {
    pub(super) fn check_release(
        &mut self,
        manual: bool,
        startup: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.nav.checking_release {
            return;
        }
        self.nav.checking_release = true;
        let download = self.prefs.auto_download;
        if manual {
            self.message = tr("updates.check").into();
            cx.notify();
        }
        let job = cx.background_executor().spawn(async move {
            let root = speakers::home().join("Updates");
            if !updates::begin_check(&root, startup) {
                return Ok(None);
            }
            updates::check(download, root)
        });
        cx.spawn_in(w, async move |weak, cx| {
            let result = job.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.nav.checking_release = false;
                    cx.notify();
                    if !download && this.prefs.auto_download {
                        this.check_release(manual, false, w, cx);
                        return;
                    }
                    let release = match result {
                        Ok(Some(r)) => r,
                        Ok(None) => {
                            if manual {
                                this.message = tr("updates.current").into()
                            }
                            return;
                        }
                        Err(_) => {
                            if manual {
                                this.message = tr("updates.error").into()
                            }
                            return;
                        }
                    };
                    let staged = release.file.is_some() && this.prefs.auto_download;
                    let install = staged && updates::installed();
                    if install {
                        *updates::PENDING.lock().unwrap() = release.file;
                    }
                    if !manual && !this.prefs.notify_release {
                        return;
                    }
                    let msg = format!(
                        "{} • {}",
                        release.tag,
                        tr(if install {
                            "updates.ready"
                        } else if staged {
                            "updates.folder"
                        } else {
                            "updates.available"
                        })
                    );
                    this.message = msg.clone();
                    if w.has_active_dialog(cx) || this.dialog {
                        return;
                    }
                    w.open_alert_dialog(cx, move |a, _, cx| {
                        a.centered()
                            .confirm()
                            .title(centered("VisualSubSync RS"))
                            .description(centered(msg.clone()))
                            .footer(footer(
                                tr(if staged {
                                    "updates.folder"
                                } else {
                                    "updates.available"
                                }),
                                Some(tr("close")),
                                cx,
                            ))
                            .on_ok(move |_, _, cx| {
                                if staged {
                                    cx.open_with_system(&speakers::home().join("Updates"))
                                } else {
                                    cx.open_url(updates::RELEASES)
                                }
                                true
                            })
                    });
                })
            });
        })
        .detach();
    }
}
