use super::{
    Editor,
    mpv::{Player, Request},
};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::{prelude::*, *};
use std::time::Duration;

#[cfg(windows)]
mod win {
    use gpui_kit::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: isize,
            menu: isize,
            instance: isize,
            param: *const std::ffi::c_void,
        ) -> isize;
        fn SetWindowPos(
            handle: isize,
            after: isize,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
        fn SetWindowRgn(handle: isize, region: isize, redraw: i32) -> i32;
        fn ShowWindow(handle: isize, cmd: i32) -> i32;
        fn DestroyWindow(handle: isize) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateRectRgn(left: i32, top: i32, right: i32, bottom: i32) -> isize;
        fn CombineRgn(dest: isize, first: isize, second: isize, mode: i32) -> i32;
        fn DeleteObject(object: isize) -> i32;
    }

    pub fn clip(id: isize, w: i32, h: i32, holes: &[[i32; 4]]) -> bool {
        unsafe {
            if holes.is_empty() {
                return SetWindowRgn(id, 0, 1) != 0;
            };
            let region = CreateRectRgn(0, 0, w, h);
            if region == 0 {
                return false;
            }
            for &[l, t, r, b] in holes {
                let popup = CreateRectRgn(l, t, r, b);
                if popup == 0 {
                    DeleteObject(region);
                    return false;
                }
                const RGN_DIFF: i32 = 4;
                let ok = CombineRgn(region, region, popup, RGN_DIFF) != 0;
                DeleteObject(popup);
                if !ok {
                    DeleteObject(region);
                    return false;
                }
            }
            // Windows takes ownership only after a successful SetWindowRgn.
            if SetWindowRgn(id, region, 1) == 0 {
                DeleteObject(region);
                return false;
            }
            true
        }
    }

    pub fn create(window: &Window) -> Option<isize> {
        let RawWindowHandle::Win32(parent) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let class: Vec<u16> = "STATIC".encode_utf16().chain([0]).collect();
        // Non-focusable child host, owned by GPUI's window thread. mpv embeds
        // its own swapchain inside this host instead of replacing the main HWND.
        let id = unsafe {
            CreateWindowExW(
                0,
                &class[0],
                std::ptr::null(),
                0x40000000 | 0x02000000 | 0x04000000,
                0,
                0,
                320,
                180,
                parent.hwnd.get(),
                0,
                0,
                std::ptr::null(),
            )
        };
        (id != 0).then_some(id)
    }
    pub fn place(id: isize, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            SetWindowPos(id, 0, x, y, w, h, 0x0010 | 0x0040);
        }
    }
    pub fn hide(id: isize) {
        unsafe {
            ShowWindow(id, 0);
        }
    }
    pub fn close(id: isize) {
        unsafe {
            DestroyWindow(id);
        }
    }
}
#[cfg(not(windows))]
mod win {
    pub fn create(_: &gpui_kit::Window) -> Option<isize> {
        None
    }
    pub fn place(_: isize, _: i32, _: i32, _: i32, _: i32) {}
    pub fn clip(_: isize, _: i32, _: i32, _: &[[i32; 4]]) -> bool {
        true
    }
    pub fn hide(_: isize) {}
    pub fn close(_: isize) {}
}

pub struct Native {
    clip: std::rc::Rc<std::cell::RefCell<Vec<[i32; 4]>>>,
    handle: isize,
    player: Player,
    pub draft: Option<super::cinema::Draft>,
    pub muted: bool,
    pub cinema_rate: Option<u64>,
    pub cinema_scale: u16,
    rect: std::rc::Rc<std::cell::Cell<Option<[i32; 4]>>>,
    pub dirty: bool,
}
impl Drop for Native {
    fn drop(&mut self) {
        self.stop();
        win::close(self.handle);
    }
}
impl Native {
    pub fn set_mute(&mut self, muted: bool) {
        self.muted = muted;
        self.player.send(Request::Mute(muted));
    }
    pub fn set_cinema_rate(&mut self, rate: u64) {
        self.cinema_rate = Some(rate);
        self.player.send(Request::Speed(rate));
    }
    pub fn apply_subtitle_scale(&self, percent: u16) {
        self.player.send(Request::SubtitleScale(percent));
    }
    pub fn stop(&self) {
        self.player.send(Request::Stop)
    }
    pub fn hide(&self) {
        if self.rect.take().is_some() {
            win::hide(self.handle)
        }
    }
    pub fn surface(&self) -> impl IntoElement + use<> {
        let id = self.handle;
        let rect = self.rect.clone();
        let clip = self.clip.clone();
        canvas(
            |_, _, _| PopupMenu::begin_menu_bounds(),
            move |bounds, _, w, _| {
                let scale = w.scale_factor();
                let device = |v: Pixels| (f32::from(v) * scale).round() as i32;
                let next = [
                    device(bounds.left()),
                    device(bounds.top()),
                    device(bounds.size.width).max(1),
                    device(bounds.size.height).max(1),
                ];
                let holes = PopupMenu::take_menu_bounds()
                    .into_iter()
                    .filter_map(|bounds| {
                        let lo = |p: Pixels| (f32::from(p) * scale).floor() as i32;
                        let hi = |p: Pixels| (f32::from(p) * scale).ceil() as i32;
                        super::movie_clip::overlap(
                            next,
                            Some([
                                lo(bounds.left()),
                                lo(bounds.top()),
                                hi(bounds.right()),
                                hi(bounds.bottom()),
                            ]),
                        )
                    })
                    .collect::<Vec<_>>();
                let moved = rect.replace(Some(next)) != Some(next);
                if (*clip.borrow() != holes || (moved && !holes.is_empty()))
                    && win::clip(id, next[2], next[3], &holes)
                {
                    clip.replace(holes);
                }
                if moved {
                    win::place(id, next[0], next[1], next[2], next[3]);
                }
            },
        )
        .size_full()
    }
}
impl Editor {
    pub fn init_native(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !cfg!(windows) || self.video.native.is_some() || self.video.failed || !self.streams.video
        {
            return;
        }
        let Some(path) = self.media.clone() else {
            return;
        };
        let Some(handle) = win::create(w) else {
            self.video.failed = true;
            return;
        };
        self.video.native = Some(Native {
            handle,
            player: Player::start(handle, path),
            draft: None,
            muted: false,
            cinema_rate: None,
            cinema_scale: 100,
            dirty: true,
            rect: Default::default(),
            clip: Default::default(),
        });
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
                let active = weak.update(cx, |this, cx| {
                    let Some(native) = &this.video.native else {
                        return false;
                    };
                    if native.handle != handle {
                        return false;
                    }
                    let head = if this.video.playing {
                        native.player.time()
                    } else {
                        None
                    };
                    if head.is_none()
                        && this.playhead.is_some()
                        && this.nav.repeat
                        && !this.prefs.cinema
                        && let Some((a, b)) = this.nav.range
                    {
                        this.playhead = None;
                        this.native_seek(a, Some(b));
                        return true;
                    }
                    if head != this.playhead {
                        if this.prefs.cinema
                            && head.is_none()
                            && this.prefs.paused.is_none()
                            && this.playhead.is_some_and(|t| {
                                t + 300 >= this.streams.duration_ms && this.streams.duration_ms > 0
                            })
                        {
                            this.prefs.paused = Some(this.streams.duration_ms);
                            this.video.playing = false;
                        }
                        this.playhead = head;
                        cx.notify();
                    }
                    if let Ok(error) = native.player.errors.try_recv() {
                        this.video.native = None;
                        this.video.failed = true;
                        this.video.playing = false;
                        this.video.target = None;
                        this.message = format!(
                            "libmpv • {} • {}",
                            super::i18n::message(&error),
                            super::tr("ffmpeg_mode")
                        );
                        cx.notify();
                        return false;
                    }
                    true
                });
                if !matches!(active, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }
    pub fn native_seek(&mut self, start: u64, end: Option<u64>) {
        let external = self.external_audio().cloned();
        let Some(native) = &mut self.video.native else {
            return;
        };
        let subs = if native.dirty {
            let rows =
                super::video::preview_rows(&self.rows, self.nav.scenes, self.nav.search.delivery);
            native.dirty = false;
            Some(if let Some(ass) = &self.ass {
                (ass.encode(&rows), true)
            } else {
                let visible = rows
                    .iter()
                    .filter(|r| !r.2.trim().is_empty())
                    .cloned()
                    .collect::<Vec<_>>();
                (super::encode(&visible), false)
            })
        } else {
            None
        };
        let track = if self.streams.audio.is_empty() {
            None
        } else {
            Some(self.track)
        };
        native.player.send(Request::Show {
            rate: native.cinema_rate.or(self.nav.rate).unwrap_or(100),
            start,
            end,
            track,
            external,
            subs,
        });
        self.video.target = Some(start);
        self.video.playing = end.is_some();
    }
}
