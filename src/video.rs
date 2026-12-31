use super::Editor;
use gpui_kit::{prelude::*, *};
use std::{
    io::Read,
    path::Path,
    process::{Child, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};
use vss_dark::audio::command;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
#[derive(Default)]
pub struct Preview {
    pub native: Option<super::native::Native>,
    pub failed: bool,
    pub hidden: bool,
    pub edge: Option<u64>,
    pub target: Option<u64>,
    generation: u64,
    decoder: Option<Child>,
    frame: Option<Arc<RenderImage>>,
    error: bool,
    pub playing: bool,
}
pub(super) fn terminate(mut child: Child) {
    std::thread::spawn(move || {
        let _ = child.kill();
        let _ = child.wait();
    });
}

impl Preview {
    pub fn invalidate(&mut self) {
        self.target = None;
        if let Some(native) = &mut self.native {
            native.dirty = true;
        }
    }
    pub fn cancel(&mut self) {
        if let Some(native) = &self.native {
            native.stop();
        }
        self.generation += 1;
        self.playing = false;
        if let Some(child) = self.decoder.take() {
            terminate(child);
        }
    }
    fn clear(&mut self, w: &mut Window) {
        if let Some(old) = self.frame.take() {
            let _ = w.drop_image(old);
        }
    }
}
fn decoder(
    path: &Path,
    start: u64,
    duration: Option<u64>,
    rate: (u64, u64),
    styles: Option<&Path>,
) -> std::io::Result<Child> {
    let mut ff = command("ffmpeg");
    ff.args([
        "-nostdin",
        "-v",
        "error",
        "-ss",
        &format!("{}ms", start.saturating_sub(1)),
        "-i",
    ])
    .arg(std::path::absolute(path)?)
    .args(["-map", "0:V:0", "-an", "-sn", "-dn", "-threads", "2"]);
    let scale = "scale=640:360:force_original_aspect_ratio=decrease,pad=640:360:(ow-iw)/2:(oh-ih)/2,setsar=1";
    let mut filters = String::new();
    if let Some(dir) = styles {
        ff.current_dir(dir);
        // libass needs the source timeline, even after input seeking. Reset PTS
        // before passing frames to the raw preview clock.
        filters = format!(
            "settb=AVTB,setpts=PTS-STARTPTS+{}*1000,ass=preview.ass:shaping=complex,setpts=PTS-STARTPTS,",
            start
        );
    }
    let scale = format!("{filters}{scale}");
    if let Some(ms) = duration {
        ff.args([
            "-t",
            &format!("{ms}ms"),
            "-vf",
            &format!("fps={}/{},{scale}", rate.0, rate.1),
        ]);
    } else {
        ff.args(["-frames:v", "1", "-vf", &scale]);
    }
    ff.args(["-pix_fmt", "bgra", "-f", "rawvideo", "pipe:1"])
        .stdout(Stdio::piped())
        .spawn()
}
fn frame_delay(index: u64, (num, den): (u64, u64)) -> Duration {
    Duration::from_nanos(((index as u128 * den as u128 * 1_000_000_000) / num as u128) as u64)
}
fn read_frame(input: &mut impl Read) -> Option<Arc<RenderImage>> {
    let mut bytes = vec![0; (WIDTH * HEIGHT * 4) as usize];
    input.read_exact(&mut bytes).ok()?;
    let pixels = image::RgbaImage::from_raw(WIDTH, HEIGHT, bytes)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}
impl Editor {
    pub fn preview_at(
        &mut self,
        start: u64,
        duration: Option<u64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.media.clone() else {
            return;
        };
        self.video.cancel();
        self.video.clear(w);
        self.video.error = false;
        self.video.target = Some(start);
        self.video.playing = duration.is_some();
        let rate = self.streams.fps.map(|r| r.ratio()).unwrap_or((25, 1));
        let token = self.video.generation;
        let speed = self.nav.rate.unwrap_or(100) as f64 / 100.;
        let styles = self.ass.as_ref().map(|doc| {
            doc.encode(&preview_rows(
                &self.rows,
                self.nav.scenes,
                self.nav.search.delivery,
            ))
        });
        cx.spawn_in(w, async move |weak, cx| {
            if duration.is_none() {
                cx.background_executor()
                    .timer(Duration::from_millis(85))
                    .await;
            }
            let temp = if let Some(source) = styles {
                let file = cx
                    .background_executor()
                    .spawn(async move {
                        let dir = tempfile::tempdir().ok()?;
                        std::fs::write(dir.path().join("preview.ass"), source).ok()?;
                        Some(dir)
                    })
                    .await;
                if file.is_none() {
                    let _ = weak.update(cx, |this, cx| {
                        if this.video.generation == token {
                            this.video.error = true;
                            this.video.playing = false;
                            cx.notify();
                        }
                    });
                    return;
                }
                file
            } else {
                None
            };
            if weak
                .update(cx, |this, _| this.video.generation == token)
                .ok()
                != Some(true)
            {
                return;
            }
            let dir = temp.as_ref().map(|d| d.path().to_owned());
            let mut result = Some(
                cx.background_executor()
                    .spawn(async move { decoder(&path, start, duration, rate, dir.as_deref()) })
                    .await,
            );
            let Ok(Some(mut pipe)) = weak.update(cx, |this, cx| {
                if this.video.generation != token {
                    return None;
                }
                match result.take().unwrap() {
                    Ok(mut child) => {
                        let pipe = child.stdout.take();
                        this.video.decoder = Some(child);
                        pipe
                    }
                    Err(_) => {
                        this.video.error = true;
                        this.video.playing = false;
                        cx.notify();
                        None
                    }
                }
            }) else {
                if let Some(Ok(child)) = result {
                    terminate(child);
                }
                return;
            };
            let mut clock = None;
            let mut frame_no = 0u64;
            loop {
                let (next, frame) = cx
                    .background_executor()
                    .spawn(async move {
                        let data = read_frame(&mut pipe);
                        (pipe, data)
                    })
                    .await;
                pipe = next;
                if frame.is_none() {
                    break;
                }
                if let Some(epoch) = clock {
                    let deadline: Instant = epoch + frame_delay(frame_no, rate).div_f64(speed);
                    let delay = deadline.saturating_duration_since(Instant::now());
                    if !delay.is_zero() {
                        cx.background_executor().timer(delay).await;
                    }
                }
                let keep = cx.update(|w, cx| {
                    weak.update(cx, |this, cx| {
                        if this.video.generation != token {
                            return false;
                        }
                        this.video.clear(w);
                        this.video.frame = frame;
                        cx.notify();
                        true
                    })
                });
                if !matches!(keep, Ok(Ok(true))) {
                    return;
                }
                clock.get_or_insert_with(Instant::now);
                frame_no += 1;
                if duration.is_none() {
                    break;
                }
            }
            let _ = weak.update(cx, |this, cx| {
                if this.video.generation == token {
                    this.video.error = frame_no == 0;
                    this.video.cancel();
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub fn refresh_preview(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Custom editor panels obscure the preview. GPUI dialogs report their bounds. Defer media initialization and seeks.
        // Wait for row selection and any scene/position edit to finish before seeking.
        if self.modal() || self.selection.dragging {
            return;
        }
        self.init_native(w, cx);
        if self.video.hidden
            && let Some(native) = &self.video.native
        {
            native.hide();
            return;
        }
        if self.video.hidden || !self.streams.video {
            if self.video.target.take().is_some() {
                self.video.cancel();
                self.video.clear(w);
            }
            return;
        }
        let cue = self.current();
        let time = self
            .video
            .edge
            .or_else(|| {
                self.timeline.offset.map(|t| {
                    (t + self.timeline.zoom.unwrap_or(12000) / 2)
                        .min(self.timeline.duration().saturating_sub(50))
                })
            })
            .unwrap_or(cue.0);
        if !self.video.playing && self.video.target != Some(time) && self.drag.is_none() {
            if self.video.native.is_some() {
                self.native_seek(time, None);
            } else {
                self.preview_at(time, None, w, cx);
            }
        }
    }
    pub fn picture(&self) -> impl IntoElement {
        let mut panel = div()
            .id("movie")
            .test_support()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .max_w(relative(0.65))
            .flex_none()
            .h_full()
            .bg(rgb(0x000000))
            .overflow_hidden();
        if let Some(width) = self.movie_width {
            panel = panel.w(width)
        } else {
            panel.style().aspect_ratio = Some(self.streams.aspect.unwrap_or(16. / 9.));
        }
        if let Some(native) = &self.video.native {
            if self.modal() {
                native.hide();
                return panel;
            }
            return panel.child(native.surface());
        }
        if let Some(frame) = &self.video.frame {
            panel = panel.child(
                img(frame.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
            let t = self.video.target.unwrap_or(0);
            if self.ass.is_none()
                && let Some(cue) = self.rows[..self.rows.partition_point(|r| r.0 <= t)]
                    .iter()
                    .rev()
                    .find(|r| {
                        t < r.1
                            && !r.2.is_empty()
                            && self
                                .nav
                                .search
                                .delivery
                                .is_none_or(|f| r.delivery().includes(f))
                    })
            {
                panel = panel.child(
                    div()
                        .absolute()
                        .bottom_1()
                        .max_w_full()
                        .bg(rgba(0x000000bf))
                        .px_2()
                        .text_center()
                        .text_color(rgb(0xffffff))
                        .child(cue.2.clone()),
                );
            }
        } else {
            panel = panel.child(super::tr(if self.video.error {
                if self.ass.is_some() {
                    "check_ffmpeg_and_libass"
                } else {
                    "video.no_frame"
                }
            } else {
                "video.loading"
            }));
        }
        panel
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn exact_playback_clock() {
        for n in [24000, 30000] {
            assert_eq!(super::frame_delay(n * 36, (n, 1001)).as_secs_f64(), 36036.);
        }
    }
    #[test]
    #[ignore = "requires ffmpeg"]
    fn preview_frames() {
        let path = std::env::temp_dir().join(format!("vss-preview-{}.mkv", std::process::id()));
        assert!(
            super::command("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=red:s=160x90:r=25:d=1",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=blue:s=160x90:r=25:d=1",
                    "-filter_complex",
                    "[0:v][1:v]concat=n=2:v=1:a=0",
                    "-c:v",
                    "ffv1"
                ])
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let mut child = super::decoder(&path, 1000, None, (25, 1), None).unwrap();
        let image = super::read_frame(child.stdout.as_mut().unwrap()).unwrap();
        assert!(image.as_bytes(0).unwrap()[0] > 220);
        assert!(child.wait().unwrap().success());
        let mut child = super::decoder(&path, 800, Some(400), (25, 1), None).unwrap();
        let mut frames = vec![];
        while let Some(image) = super::read_frame(child.stdout.as_mut().unwrap()) {
            frames.push(image.as_bytes(0).unwrap()[0]);
        }
        assert!(child.wait().unwrap().success());
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("preview.ass"),r"[Script Info]
ScriptType: v4.00+
PlayResX: 640
PlayResY: 360
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Green,Arial,60,&H0000FF00,&H00000000,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,1,0,8,10,10,10,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:01.50,Green,,0,0,0,,TEST").unwrap();
        let mut styled = super::decoder(&path, 1100, None, (25, 1), Some(temp.path())).unwrap();
        let frame = super::read_frame(styled.stdout.as_mut().unwrap()).unwrap();
        assert!(styled.wait().unwrap().success());
        let green = frame
            .as_bytes(0)
            .unwrap()
            .chunks_exact(4)
            .position(|p| p[1] > 160 && p[0] < 90)
            .unwrap();
        assert!(green < 640 * 110);
        std::fs::remove_file(path).unwrap();
        assert_eq!(frames.len(), 10);
        assert!(frames[0] < 10 && frames[9] > 220);
    }
}

pub fn preview_rows(
    rows: &[super::Cue],
    show: bool,
    delivery: Option<bool>,
) -> std::borrow::Cow<'_, [super::Cue]> {
    if !show && delivery.is_none() {
        return std::borrow::Cow::Borrowed(rows);
    }
    let mut marked = rows
        .iter()
        .filter(|r| delivery.is_none_or(|f| r.delivery().includes(f)))
        .cloned()
        .collect::<Vec<_>>();
    for row in &mut marked {
        if show && row.3.as_ref().is_some_and(|e| e.scene) {
            row.2.insert_str(0, "◆ ")
        }
    }
    std::borrow::Cow::Owned(marked)
}

#[cfg(test)]
#[::core::prelude::v1::test]
fn preview_overlapping_deliveries() {
    use crate::srt::{Cue, Delivery};
    let mut rows = vec![
        Cue(0, 1000, "Voice".into(), None),
        Cue(0, 1000, "Sign".into(), None),
    ];
    rows[1].ensure_actor().delivery = Delivery::ForcedOnly;
    rows[1].ensure_actor().scene = true;
    assert_eq!(&*preview_rows(&rows, false, Some(false)), &rows[..1]);
    assert_eq!(&*preview_rows(&rows, false, Some(true)), &rows[1..]);
    assert_eq!(preview_rows(&rows, true, Some(true))[0].2, "◆ Sign");
    assert_eq!(preview_rows(&rows, false, None)[1].2, "Sign");
}
