use super::*;
use gpui_kit::component::button::ButtonCustomVariant;

// Keep the full hover target outside the list, including its row backgrounds.
#[track_caller]
pub(super) fn scroll_column(
    body: impl IntoElement,
    handle: &(impl gpui_kit::component::scroll::ScrollbarHandle + Clone),
) -> Div {
    use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
    // The default viewport is the tracked list even inside a separate column.
    let scrollbar = Scrollbar::vertical(handle)
        .viewport_from_layout()
        .mode(ScrollbarMode::Always)
        .styles(|s| {
            s.thumb(|t| t.width(px(6.)).inset(px(2.)))
                .thumb_hover(|t| t.width(px(10.)).inset(px(2.)))
                .thumb_active(|t| t.width(px(10.)).inset(px(2.)))
        });
    div()
        .flex()
        .min_w_0()
        .child(div().flex_1().min_w_0().overflow_hidden().child(body))
        .child(div().relative().flex_none().w(px(16.)).child(scrollbar))
}

pub(super) const PLAY_BACKGROUND: u32 = 0xe6e8eb;

#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub fg: Hsla,
    pub hover_fg: Hsla,
    pub bg: Hsla,
    pub hover: Hsla,
    pub pressed: Hsla,
}

pub(super) fn overlay(cx: &App, alpha: f32) -> Hsla {
    let color: Hsla = rgb(if cx.theme().mode.is_dark() {
        0xffffff
    } else {
        0
    })
    .into();
    color.opacity(alpha)
}

pub(super) fn colors(dark: bool, active: bool) -> Colors {
    let neutral: Hsla = rgb(if dark { 0xffffff } else { 0 }).into();
    if active {
        let blue: Hsla = rgb(0x398fff).into();
        let fg = rgb(if dark { 0x6cb2ff } else { 0x004e99 }).into();
        Colors {
            fg,
            hover_fg: fg,
            bg: blue.opacity(0.20),
            hover: blue.opacity(0.28),
            pressed: blue.opacity(0.35),
        }
    } else {
        Colors {
            fg: rgb(if dark { 0xb8bcc2 } else { 0x384353 }).into(),
            hover_fg: neutral,
            bg: neutral.opacity(0.),
            hover: neutral.opacity(0.08),
            pressed: neutral.opacity(0.12),
        }
    }
}

pub(super) fn palette(active: bool, cx: &App) -> Colors {
    colors(cx.theme().mode.is_dark(), active)
}

impl Colors {
    fn apply(self, button: Button, cx: &App) -> Button {
        button.custom(
            ButtonCustomVariant::new(cx)
                .shadow(false)
                .color(self.bg)
                .foreground(self.fg)
                .hover(self.hover)
                .hover_foreground(self.hover_fg)
                .active(self.pressed),
        )
    }

    pub fn tile(self, tile: Stateful<Div>) -> Stateful<Div> {
        tile.bg(self.bg)
            .text_color(self.fg)
            .hover(move |d| d.bg(self.hover).text_color(self.hover_fg))
            .active(move |d| d.bg(self.pressed))
    }
}

pub(super) fn ui_button(id: impl Into<ElementId>, cx: &App) -> Button {
    let button = Button::new(id)
        .border_0()
        .h(px(30.))
        .rounded(px(6.))
        .px(px(8.));
    palette(false, cx).apply(button, cx)
}

pub(super) trait ToggleStyle {
    fn indicate(self, active: bool, cx: &App) -> Self;
}
impl ToggleStyle for Button {
    fn indicate(self, active: bool, cx: &App) -> Self {
        // GPUI's selected style suppresses hover. Keep the semantic selection
        // and supply the actual idle fill (custom backgrounds default to 20%).
        let colors = palette(active, cx);
        colors.apply(self.aria_selected(active), cx).bg(colors.bg)
    }
}

pub(super) fn editable_value(button: Button, cx: &App) -> Button {
    let fg = cx.theme().foreground;
    let bg = overlay(cx, 0.085);
    Colors {
        fg,
        hover_fg: fg,
        bg,
        hover: overlay(cx, 0.15),
        pressed: palette(true, cx).hover,
    }
    .apply(button, cx)
    .bg(bg)
    .border_1()
    .border_color(overlay(cx, 0.18))
}

pub(super) fn play(button: Button, cx: &App) -> Button {
    let fg = rgb(0x15191f).into();
    Colors {
        fg,
        hover_fg: fg,
        bg: rgb(PLAY_BACKGROUND).into(),
        hover: rgb(0xffffff).into(),
        pressed: rgb(0xc9d2dc).into(),
    }
    .apply(button, cx)
    .h(px(34.))
    .rounded(px(17.))
}

pub(super) fn dropdown(id: impl Into<ElementId>, label: String, active: bool, cx: &App) -> Button {
    dropdown_style(id, label, active, false, cx)
}
pub(super) fn field_dropdown(
    id: impl Into<ElementId>,
    label: String,
    active: bool,
    cx: &App,
) -> Button {
    dropdown_style(id, label, active, true, cx).w_full()
}
fn dropdown_style(
    id: impl Into<ElementId>,
    label: String,
    active: bool,
    field: bool,
    cx: &App,
) -> Button {
    ui_button(id, cx)
        .indicate(active, cx)
        .accessibility_label(label.clone())
        .child(
            bar()
                .gap_1()
                .when(field, |d| d.w_full().justify_between())
                .when(!label.is_empty(), |d| {
                    d.child(div().min_w_0().truncate().child(label))
                })
                .child(
                    gpui_kit::svg()
                        .data(include_bytes!("../assets/toolbar/chevron.svg"))
                        .size(px(12.))
                        .text_color(palette(active, cx).fg),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::colors;
    #[test]
    fn selected_controls_keep_their_ink_on_hover() {
        for dark in [true, false] {
            let on = colors(dark, true);
            let off = colors(dark, false);
            assert_eq!(on.fg, on.hover_fg);
            assert_ne!(on.fg, off.fg);
            assert_eq!(off.bg.a, 0.);
            for state in [on, off] {
                assert!(state.bg.a < state.hover.a && state.hover.a < state.pressed.a);
            }
        }
    }
}

pub(super) fn copy_message(id: impl Into<ElementId>, message: String, cx: &App) -> Button {
    ui_button(id, cx)
        .label(tr("copy"))
        .flex_none()
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(message.clone()))
        })
}
