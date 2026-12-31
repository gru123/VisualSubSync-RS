use super::*;
use gpui_kit::component::Sizable;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};
pub const AUDIO: usize = 0;
pub const SCENES: usize = 1;
pub struct Job {
    start: Instant,
    position: Arc<AtomicU64>,
    total: u64,
}
fn elapsed(t: Duration) -> String {
    let s = t.as_secs();
    if s < 60 {
        format!("{:.1} s", t.as_secs_f64())
    } else {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }
}
impl Editor {
    pub fn begin(&mut self, slot: usize, cx: &mut Context<Self>) -> Arc<AtomicU64> {
        let position = Arc::new(AtomicU64::new(0));
        self.jobs[slot] = Some(Job {
            start: Instant::now(),
            position: position.clone(),
            total: if slot == 2 {
                0
            } else {
                self.streams.duration_ms.max(if slot == SCENES {
                    self.timeline.duration()
                } else {
                    0
                })
            },
        });
        let key = position.clone();
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                if !matches!(
                    weak.update(cx, |this, cx| {
                        if this.jobs[slot]
                            .as_ref()
                            .is_some_and(|job| Arc::ptr_eq(&key, &job.position))
                        {
                            cx.notify();
                            true
                        } else {
                            false
                        }
                    }),
                    Ok(true)
                ) {
                    break;
                }
            }
        })
        .detach();
        position
    }
    pub fn finish_job(&mut self, slot: usize, summary: &str) {
        if let Some(job) = self.jobs[slot].take() {
            self.message = format!(
                "{}  •  {}",
                i18n::message(summary),
                elapsed(job.start.elapsed())
            );
        }
    }
    pub fn meters(&self, cx: &App) -> Vec<Div> {
        self.jobs
            .iter()
            .enumerate()
            .filter_map(|(i, job)| {
                let job = job.as_ref()?;
                let elapsed_time = job.start.elapsed();
                let done = job.position.load(Ordering::Relaxed);
                let name = if i == 2 {
                    tr("speaker_diarization").to_string()
                } else if i == SCENES {
                    format!("{} • {}", tr("scenes"), self.scenes.backend())
                } else {
                    "Audio".to_string()
                };
                let (fraction, info) = if i == 2 {
                    (0.25, String::new())
                } else if job.total > 0 {
                    let p = (done as f32 / job.total as f32).min(0.99);
                    (p, format!("{}%", (p * 100.) as u32))
                } else {
                    (0.25, format!("{} s", done / 1000))
                };
                let mut fill = div()
                    .absolute()
                    .h_full()
                    .rounded_sm()
                    .w(relative(fraction))
                    .bg(cx.theme().warning);
                if job.total == 0 {
                    fill = fill.left(relative(
                        0.375 * (1. + (elapsed_time.as_secs_f32() * 3.).sin()),
                    ));
                }
                Some(
                    bar()
                        .text_color(cx.theme().warning)
                        .child(format!("{name}  {info}"))
                        .child(
                            div()
                                .relative()
                                .w(px(118.))
                                .h(px(6.))
                                .rounded_sm()
                                .bg(cx.theme().border)
                                .child(fill),
                        )
                        .child(elapsed(elapsed_time)),
                )
            })
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReadId {
    Project(u64),
    Subtitles(u64),
    Media(u64),
}

pub(super) enum ReadOp {
    Project,
    Subtitles(ActionKind, Option<&'static encoding_rs::Encoding>),
    Media(Option<usize>),
}

pub(super) struct Opening {
    id: ReadId,
    session: usize,
    generation: u64,
    path: PathBuf,
    op: ReadOp,
    stage: u8,
}

impl Opening {
    fn current(&self, editor: &Editor) -> bool {
        match self.id {
            ReadId::Project(_) => {
                self.session == editor.prefs.session && self.generation == editor.generation
            }
            ReadId::Subtitles(_) => self.session == editor.prefs.session,
            ReadId::Media(generation) => generation == editor.generation,
        }
    }
}

impl Editor {
    pub(super) fn begin_read(
        &mut self,
        id: ReadId,
        path: &std::path::Path,
        op: ReadOp,
        cx: &mut Context<Self>,
    ) {
        self.opening = Some(Opening {
            id,
            session: self.prefs.session,
            generation: self.generation,
            path: path.to_owned(),
            op,
            stage: 0,
        });
        cx.notify();
        // Fast local reads should not shift the panels for a single frame.
        cx.spawn(async move |weak, cx| {
            for (delay, stage) in [(300, 1), (1700, 2), (13000, 3)] {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let active = weak.update(cx, |this, cx| {
                    let Some(read) = this.opening.as_mut().filter(|r| r.id == id) else {
                        return false;
                    };
                    read.stage = stage;
                    cx.notify();
                    true
                });
                if !matches!(active, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn end_read(&mut self, id: ReadId, cx: &mut Context<Self>) {
        if self.opening.as_ref().is_some_and(|r| r.id == id) {
            self.opening = None;
            cx.notify();
        }
    }

    fn resolve_read(&mut self, id: ReadId, retry: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self
            .opening
            .as_ref()
            .is_some_and(|r| r.id == id && r.current(self))
        {
            return;
        }
        let read = self.opening.take().unwrap();
        // Invalidate the pending callback even if the OS is still blocked on I/O.
        match read.op {
            ReadOp::Media(track) => {
                self.generation += 1;
                self.loading = false;
                self.media = None;
                self.message.clear();
                if retry {
                    self.open_media_track(read.path, track, w, cx);
                }
            }
            ReadOp::Project => {
                self.project_request += 1;
                if retry {
                    self.open_project(read.path, w, cx);
                }
            }
            ReadOp::Subtitles(action, encoding) => {
                self.project_request += 1;
                if retry {
                    self.read_subtitles(read.path, action, encoding, w, cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn opening_overlay(&self, cx: &mut Context<Self>) -> Option<Div> {
        let read = self
            .opening
            .as_ref()
            .filter(|r| r.stage > 0 && r.current(self))?;
        let id = read.id;
        let label = match read.stage {
            3 => tr("drive.timeout"),
            2 => tr("drive.wait"),
            _ => match id {
                ReadId::Project(_) => tr("opening_project"),
                ReadId::Subtitles(_) => tr("loading_subtitles"),
                ReadId::Media(_) => tr("opening_media"),
            },
        };
        let dim = !self.rows.is_empty();
        let card = div()
            .max_w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .when(dim, |d| {
                d.p_3()
                    .bg(rgb(0x1b1d21))
                    .border_1()
                    .border_color(rgba(0xffffff14))
                    .rounded(px(10.))
            })
            .when(read.stage < 3, |d| {
                d.child(
                    gpui_kit::component::spinner::Spinner::new()
                        .with_size(px(32.))
                        .ease(|t| t)
                        .color(rgb(0x6cb2ff).into()),
                )
            })
            .child(
                div()
                    .text_size(px(14.))
                    .when(dim, |d| d.text_color(rgb(0xe6e8eb)))
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(if dim {
                        rgb(0x8b9098).into()
                    } else {
                        cx.theme().muted_foreground
                    })
                    .truncate()
                    .max_w_full()
                    .child(short_path(&read.path.to_string_lossy())),
            )
            .when(read.stage >= 2, |d| {
                d.child(
                    bar()
                        .when(read.stage == 3, |b| {
                            b.child(
                                ui_button("retry-read", cx)
                                    .label(tr("drive.retry"))
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.resolve_read(id, true, w, cx)
                                    })),
                            )
                        })
                        .child(ui_button("cancel-read", cx).label(tr("cancel")).on_click(
                            cx.listener(move |this, _, w, cx| this.resolve_read(id, false, w, cx)),
                        )),
                )
            });
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .when(dim, |d| d.bg(rgba(0x00000099)))
                .child(card),
        )
    }
}

fn short_path(path: &str) -> String {
    let n = path.chars().count();
    if n <= 60 {
        return path.into();
    }
    path.chars()
        .take(20)
        .chain(['…'])
        .chain(path.chars().skip(n - 39))
        .collect()
}

#[cfg(test)]
mod path_tests {
    use super::short_path;
    #[test]
    fn shortens_unicode_paths_in_the_middle() {
        assert_eq!(short_path("Łódź/film"), "Łódź/film");
        let path = short_path(&format!("D:/{}film.vssprj", "ą".repeat(90)));
        assert!(
            path.starts_with("D:/") && path.ends_with("film.vssprj") && path.chars().count() == 60
        );
    }
}
