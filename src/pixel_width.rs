// Match TVSSCoreWrapper.MeasureStringWidth and the JS default font.
// One private GDI context per UI thread, reused across visible rows.
#[cfg(windows)]
mod gdi {
    use windows_sys::Win32::{Foundation::SIZE, Graphics::Gdi::*};
    struct Measure {
        dc: HDC,
        font: HFONT,
    }
    impl Measure {
        fn new() -> Option<Self> {
            // SAFETY: the compatible DC and selected font stay on this thread until Drop.
            unsafe {
                let dc = CreateCompatibleDC(std::ptr::null_mut());
                if dc.is_null() {
                    return None;
                }
                let mut spec = LOGFONTW::default();
                spec.lfHeight = -((18 * GetDeviceCaps(dc, LOGPIXELSY as i32) + 36) / 72);
                spec.lfWeight = FW_BOLD as i32;
                for (dest, c) in spec.lfFaceName.iter_mut().zip("Arial".encode_utf16()) {
                    *dest = c;
                }
                let font = CreateFontIndirectW(&spec);
                if font.is_null() || SelectObject(dc, font).is_null() {
                    DeleteDC(dc);
                    if !font.is_null() {
                        DeleteObject(font);
                    }
                    return None;
                }
                Some(Self { dc, font })
            }
        }
    }
    impl Drop for Measure {
        fn drop(&mut self) {
            // Destroy the context before deleting its selected font.
            unsafe {
                DeleteDC(self.dc);
                DeleteObject(self.font);
            }
        }
    }
    thread_local! {static MEASURE:Option<Measure>=Measure::new();}
    pub fn width(text: &str) -> Option<usize> {
        if text.is_empty() {
            return Some(0);
        }
        MEASURE.with(|state| {
            let dc = state.as_ref()?.dc;
            let data: Vec<_> = text.encode_utf16().collect();
            let mut size = SIZE::default();
            // The input buffer contains exactly the requested number of UTF-16 units.
            let ok = unsafe {
                GetTextExtentPoint32W(dc, data.as_ptr(), data.len().try_into().ok()?, &mut size)
            };
            (ok != 0).then_some(size.cx as usize)
        })
    }
}
#[cfg(windows)]
pub fn width(text: &str, _: &gpui_kit::Window) -> Option<usize> {
    gdi::width(text)
}
#[cfg(not(windows))]
pub fn width(text: &str, window: &gpui_kit::Window) -> Option<usize> {
    use gpui_kit::*;
    let style = TextStyle {
        font_family: "Arial".into(),
        font_weight: FontWeight::BOLD,
        ..Default::default()
    };
    let line = window.text_system().layout_line(
        text.to_owned(),
        px(24.),
        &[style.to_run(text.len())],
        None,
    );
    Some(f32::from(line.width).round() as usize)
}

#[cfg(windows)]
pub(super) use gdi::width as script_width;
