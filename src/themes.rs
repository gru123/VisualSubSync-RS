use super::*;
use gpui_kit::component::{ThemeConfig, ThemeRegistry};
use std::rc::Rc;

// Upstream gpui-kit 1.0.0, commit 9c586e3a6ee147841a75aed97a33dcc8f47a870f.
// Keep each theme set's author and source URL in its original JSON.
const SETS: &[&str] = &[
    include_str!("../assets/themes/adventure.json"),
    include_str!("../assets/themes/alduin.json"),
    include_str!("../assets/themes/asciinema.json"),
    include_str!("../assets/themes/aurora.json"),
    include_str!("../assets/themes/ayu.json"),
    include_str!("../assets/themes/catppuccin.json"),
    include_str!("../assets/themes/everforest.json"),
    include_str!("../assets/themes/fahrenheit.json"),
    include_str!("../assets/themes/flexoki.json"),
    include_str!("../assets/themes/gruvbox.json"),
    include_str!("../assets/themes/harper.json"),
    include_str!("../assets/themes/hybrid.json"),
    include_str!("../assets/themes/jane-austen.json"),
    include_str!("../assets/themes/jellybeans.json"),
    include_str!("../assets/themes/kibble.json"),
    include_str!("../assets/themes/macos-classic.json"),
    include_str!("../assets/themes/mellifluous.json"),
    include_str!("../assets/themes/molokai.json"),
    include_str!("../assets/themes/solarized.json"),
    include_str!("../assets/themes/spaceduck.json"),
    include_str!("../assets/themes/tokyonight.json"),
    include_str!("../assets/themes/twilight.json"),
];

fn configure(theme: &mut Theme, config: &Rc<ThemeConfig>) {
    theme.apply_config(config);
    let dark_popup = theme.mode.is_dark();
    theme.colors.popover = rgb(if dark_popup { 0x25272c } else { 0xffffff }).into();
    theme.tokens.popover = theme.colors.popover.into();
    theme.colors.popover_foreground = rgb(if dark_popup { 0xf3f4f6 } else { 0x192132 }).into();
    if matches!(
        &*config.name,
        "Pride and Prejudice" | "Sense and Sensibility"
    ) {
        return;
    }
    let dark = theme.mode.is_dark();
    let accent = controls::colors(dark, true);
    theme.colors.tab_foreground = controls::colors(dark, false).fg;
    theme.colors.tab_active_foreground = accent.fg;
    theme.colors.tab_active = accent.bg;
    theme.tokens.tab_active = accent.bg.into();
    theme.colors.primary = accent.fg;
    theme.tokens.primary = accent.fg.into();
    theme.colors.primary_foreground = rgb(if dark { 0x101923 } else { 0xffffff }).into();
    theme.colors.ring = rgb(0x0078d4).into();
    if &*config.name == "Default Light" {
        let c = &mut theme.colors;
        c.foreground = rgb(0x152338).into();
        c.muted_foreground = rgb(0x48586b).into();
        c.secondary = rgb(0xeef2f6).into();
        c.border = rgb(0xc5ced8).into();
        c.list_even = rgb(0xf6f9fc).into();
        c.list_hover = rgb(0xe6f1fc).into();
        c.list_active = rgb(0xbcdcff).into();
        c.danger = rgb(0xab1832).into();
    }
}

fn select(p: &mut preferences::Prefs, config: &Rc<ThemeConfig>, cx: &mut App) {
    p.light = !config.mode.is_dark();
    p.theme_name = config.name.to_string();
    Theme::update(cx, |theme| configure(theme, config));
}

// A local registry avoids GPUI's directory watcher reloading the unmodified
// Default Light over our palette when the catalog is populated.
fn catalog(cx: &App) -> Vec<Rc<ThemeConfig>> {
    let defaults = ThemeRegistry::global(cx);
    let mut list = vec![
        defaults.default_light_theme().clone(),
        defaults.default_dark_theme().clone(),
    ];
    let mut extra = ThemeRegistry::default();
    for set in SETS {
        if let Err(e) = extra.load_themes_from_str(set) {
            eprintln!("GPUI theme: {e}");
        }
    }
    list.extend(extra.sorted_themes().into_iter().cloned());
    list
}

pub fn init(p: &mut preferences::Prefs, cx: &mut App) {
    let list = catalog(cx);
    let config = list
        .iter()
        .find(|c| &*c.name == p.theme_name.as_str())
        .unwrap_or(&list[if p.light { 0 } else { 1 }]);
    select(p, config, cx);
}

fn preview(c: gpui_kit::component::ThemeColor, wave: preferences::WaveColors) -> impl IntoElement {
    let mut panel = div()
        .w_full()
        .rounded_md()
        .overflow_hidden()
        .bg(c.background)
        .text_color(c.foreground)
        .text_xs();
    for (time, text, bg) in [
        ("00:12", "VisualSubSync", c.background),
        ("00:15", "RS", c.list_active),
    ] {
        panel = panel.child(
            div()
                .flex()
                .gap_2()
                .px_2()
                .bg(bg)
                .child(div().text_color(c.muted_foreground).child(time))
                .child(text),
        );
    }
    panel
        .child(
            div()
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(wave.background))
                .children((0..40).map(|i| {
                    div()
                        .w(px(2.))
                        .mx(px(1.))
                        .h(px((2 + (i * 7 + i * i / 3) % 17) as f32))
                        .bg(rgb(wave.wave))
                })),
        )
        .child(
            div()
                .bg(c.secondary)
                .px_2()
                .flex()
                .items_center()
                .gap_1()
                .h(px(16.))
                .children(
                    [c.primary, c.foreground, c.muted_foreground, c.danger]
                        .map(|color| div().w(px(17.)).h(px(5.)).rounded_sm().bg(color)),
                ),
        )
}

pub fn picker(view: WeakEntity<Editor>, w: &mut Window, cx: &mut App) {
    let wave = view
        .upgrade()
        .map(|v| v.read(cx).prefs.wave.colors)
        .unwrap_or_default();
    let tiles = catalog(cx)
        .into_iter()
        .map(|config| {
            let mut t = Theme::default();
            configure(&mut t, &config);
            (config, t.colors)
        })
        .collect::<Vec<_>>();
    let scroll = ScrollHandle::new();
    w.open_dialog(cx, move |d, w, cx| {
        let width = (f32::from(w.viewport_size().width) - 48.).clamp(280., 840.);
        let cols = (width as usize / 190).max(1);
        let mut grid = div()
            .id("theme-grid").track_scroll(&scroll)
            .overflow_y_scroll()
            .max_h(px(
                (f32::from(w.viewport_size().height) - 180.).clamp(140., 540.)
            ));
        let slot = || div().flex_1().min_w_0().p_1().border_2();
        for (row, group) in tiles.chunks(cols).enumerate() {
            let mut line = div().flex().gap_2().mb_2();
            for (i, (config, theme_colors)) in group.iter().enumerate() {
                let view = view.clone();
                let config = config.clone();
                let selected = cx.theme().theme_name() == &config.name;
                let label = match &*config.name {
                    "Default Light" => tr("light"),
                    "Default Dark" => tr("dark"),
                    name => name,
                };
                let colors = controls::palette(selected, cx);
                line = line.child(
                    slot()
                        .id(("theme", row * cols + i))
                        .rounded_lg()
                        .cursor_pointer()
                        .border_color(if selected {
                            colors.fg
                        } else {
                            cx.theme().transparent
                        })
                        .map(|tile| colors.tile(tile))
                        .child(preview(*theme_colors, wave))
                        .child(div().text_center().text_xs().child(label.to_owned()))
                        .on_click(move |_, w, cx| {
                            w.close_dialog(cx);
                            let _ = view.update(cx, |this, cx| {
                                select(&mut this.prefs, &config, cx);
                                this.highlight_text(cx);
                                this.persist_settings(cx);
                            });
                        }),
                );
            }
            for _ in group.len()..cols {
                line = line.child(slot().border_color(rgba(0)));
            }
            grid = grid.child(line);
        }
        d.centered()
            .w(px(width))
            .title(commands::centered(tr("theme")))
            .close_button(true)
            .child(controls::scroll_column(grid, &scroll))
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_themes_load() {
        let mut registry = super::ThemeRegistry::default();
        for set in super::SETS {
            registry.load_themes_from_str(set).unwrap();
        }
        assert_eq!(registry.themes().len(), 38);
    }
}
