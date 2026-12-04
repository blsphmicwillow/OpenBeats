//! The web app's look (src/styles.css, "Charcoal" theme) as GPUI building
//! blocks. Names follow the CSS classes they mirror.

use gpui::{
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, svg, Div,
    ElementId, Hsla, PathBuilder, SharedString, Stateful, Svg,
};
use std::borrow::Cow;

/// Theme tokens (themes.ts). Read at render time so a theme switch
/// restyles everything on the next frame.
#[allow(non_snake_case)]
pub mod tok {
    use openbeats_app::themes::Palette;
    use std::sync::RwLock;

    static CURRENT: RwLock<Palette> = RwLock::new(Palette::CHARCOAL);

    pub fn set(p: Palette) {
        *CURRENT.write().unwrap() = p;
    }
    pub fn get() -> Palette {
        *CURRENT.read().unwrap()
    }
    pub fn BG() -> u32 {
        get().bg
    }
    pub fn PANEL() -> u32 {
        get().panel
    }
    pub fn PANEL2() -> u32 {
        get().panel2
    }
    pub fn PANEL3() -> u32 {
        get().panel3
    }
    pub fn BORDER() -> u32 {
        get().border
    }
    pub fn TEXT() -> u32 {
        get().text
    }
    pub fn DIM() -> u32 {
        get().dim
    }
    pub fn ACCENT() -> u32 {
        get().accent
    }
    pub fn ACCENT_TEXT() -> u32 {
        get().accent_text
    }
    pub fn PLAYHEAD() -> u32 {
        get().playhead
    }
    pub const BLACK: u32 = 0x000000;
    pub const WHITE: u32 = 0xffffff;
}
use tok::*;

/// CSS `color-mix(in srgb, a p%, b)`.
pub fn mix(a: u32, b: u32, p: f32) -> u32 {
    let ch = |c: u32, s: u32| ((c >> s) & 0xff) as f32;
    let m = |s| (ch(a, s) * p + ch(b, s) * (1.0 - p)).round() as u32;
    (m(16) << 16) | (m(8) << 8) | m(0)
}

/// `a` with alpha `p` (for `color-mix(.., transparent)`).
pub fn alpha(c: u32, p: f32) -> Hsla {
    let mut h: Hsla = rgb(c).into();
    h.a = p;
    h
}

pub fn vgrad(top: u32, bottom: u32) -> gpui::Background {
    linear_gradient(
        180.,
        linear_color_stop(rgb(top), 0.),
        linear_color_stop(rgb(bottom), 1.),
    )
}

pub fn hgrad(left: u32, right: u32) -> gpui::Background {
    linear_gradient(
        90.,
        linear_color_stop(rgb(left), 0.),
        linear_color_stop(rgb(right), 1.),
    )
}

/// Bundled assets: the web app's icon set (src/ui/icons.tsx) as SVG files.
pub struct Assets;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        fn icon_bytes(path: &str) -> Option<&'static [u8]> {
            match path {
                $(concat!("icons/", $name, ".svg") => Some(include_bytes!(concat!("../../assets/icons/", $name, ".svg"))),)*
                _ => None,
            }
        }
        const ICON_NAMES: &[&str] = &[$($name),*];
    };
}
icons!(
    "chevron", "close", "copy", "download", "folder", "gear", "grid", "help", "logo", "loop",
    "metro", "mixer", "piano", "play", "plus", "power", "record", "redo", "save", "search",
    "sliders", "stop", "trash", "undo", "wave",
);

impl gpui::AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(icon_bytes(path).map(Cow::Borrowed))
    }
    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ICON_NAMES
            .iter()
            .map(|n| SharedString::from(format!("icons/{n}.svg")))
            .filter(|p| p.starts_with(path))
            .collect())
    }
}

pub fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// `.tbtn` — the raised transport/toolbar button.
pub fn tbtn(id: impl Into<ElementId>) -> Stateful<Div> {
    tbtn_base(id).hover(|s| s.border_color(rgb(mix(ACCENT(), BORDER(), 0.45))))
}

fn tbtn_base(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .h(px(26.))
        .min_w(px(28.))
        .px(px(7.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(BORDER()))
        .bg(vgrad(PANEL3(), mix(PANEL3(), BLACK, 0.7)))
        .text_color(rgb(TEXT()))
        .text_size(px(11.))
        .whitespace_nowrap()
        .cursor_pointer()
}

/// The `.active` states of `.tbtn`: accent, `.play` green, `.rec` red.
#[derive(Clone, Copy, PartialEq)]
pub enum Lit {
    Off,
    Accent,
    Play,
    Rec,
}

pub fn tbtn_lit(id: impl Into<ElementId>, lit: Lit) -> Stateful<Div> {
    let b = tbtn(id);
    match lit {
        Lit::Off => b,
        Lit::Accent => b
            .bg(vgrad(ACCENT(), mix(ACCENT(), BLACK, 0.72)))
            .border_color(rgb(ACCENT()))
            .text_color(rgb(ACCENT_TEXT()))
            .font_weight(gpui::FontWeight::SEMIBOLD),
        Lit::Play => b
            .bg(vgrad(0x4ade80, 0x16a34a))
            .border_color(rgb(0x22c55e))
            .text_color(rgb(0x06210f)),
        Lit::Rec => b
            .bg(vgrad(0xff6b6b, 0xb91c1c))
            .border_color(rgb(0xef4444))
            .text_color(rgb(WHITE)),
    }
}

/// `.tbtn.small`
pub fn tbtn_small(id: impl Into<ElementId>) -> Stateful<Div> {
    tbtn(id)
        .h(px(20.))
        .min_w(px(20.))
        .px(px(7.))
        .text_size(px(10.))
}

/// `.tbtn.flat`
pub fn tbtn_flat(id: impl Into<ElementId>) -> Stateful<Div> {
    tbtn_base(id)
        .bg(gpui::transparent_black())
        .border_color(gpui::transparent_black())
        .hover(|s| s.bg(rgb(PANEL3())).border_color(gpui::transparent_black()))
}

/// `.btn` — the plain dialog/panel button.
pub fn btn(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .h(px(26.))
        .px(px(11.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(BORDER()))
        .bg(rgb(PANEL3()))
        .text_color(rgb(TEXT()))
        .text_size(px(11.))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(ACCENT())))
        .child(label.into())
}

/// `.btn.ghost`
pub fn btn_ghost(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    btn(id, label).bg(gpui::transparent_black())
}

/// `.btn.ghost.small`
pub fn btn_ghost_small(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    btn(id, label)
        .bg(gpui::transparent_black())
        .h(px(22.))
        .px(px(7.))
        .text_size(px(10.))
}

/// `.btn.primary`
pub fn btn_primary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    btn(id, label)
        .bg(rgb(ACCENT()))
        .border_color(rgb(ACCENT()))
        .text_color(rgb(ACCENT_TEXT()))
        .font_weight(gpui::FontWeight::SEMIBOLD)
}

/// `.menu-btn`
pub fn menu_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    open: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px(px(8.))
        .py(px(5.))
        .rounded(px(4.))
        .text_size(px(11.5))
        .text_color(rgb(TEXT()))
        .cursor_pointer()
        .when(open, |d| d.bg(rgb(PANEL3())))
        .hover(|s| s.bg(rgb(PANEL3())))
        .child(label.into())
}

/// `.tb-group` — a top-bar cluster with a left divider.
pub fn tb_group(first: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(3.))
        .px(px(7.))
        .when(!first, |d| d.border_l_1().border_color(rgb(BORDER())))
}

/// `.display` — the LCD-style tempo/signature readout.
pub fn display(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    unit: Option<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .justify_center()
        .px(px(8.))
        .py(px(2.))
        .min_w(px(62.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(BORDER()))
        .bg(rgb(mix(BG(), BLACK, 0.78)))
        .cursor(gpui::CursorStyle::ResizeUpDown)
        .hover(|s| s.border_color(rgb(mix(ACCENT(), BORDER(), 0.5))))
        .child(
            div()
                .text_size(px(8.5))
                .text_color(rgb(DIM()))
                .child(label.into().to_uppercase()),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(3.))
                .child(
                    div()
                        .font_family(ui_font(true))
                        .text_size(px(15.))
                        .line_height(px(16.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(ACCENT()))
                        .child(value.into()),
                )
                .when_some(unit, |d, u| {
                    d.child(div().text_size(px(9.)).text_color(rgb(DIM())).child(u))
                }),
        )
}

/// `.select` — shown closed; the caller opens a menu on click.
pub fn select_box(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .h(px(25.))
        .max_w(px(170.))
        .px(px(6.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(BORDER()))
        .bg(rgb(PANEL2()))
        .text_color(rgb(TEXT()))
        .text_size(px(11.))
        .whitespace_nowrap()
        .overflow_hidden()
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(ACCENT())))
        .child(div().overflow_hidden().child(text.into()))
        .child(div().text_size(px(9.)).child("▾"))
}

/// `.chip`
pub fn chip(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(10.))
        .text_size(px(9.5))
        .text_color(rgb(ACCENT()))
        .bg(alpha(ACCENT(), 0.16))
        .border_1()
        .border_color(alpha(ACCENT(), 0.35))
        .whitespace_nowrap()
        .child(text.into())
}

/// The knob drawing from src/ui/Knob.tsx: a 270° track, the value arc,
/// a cap and a pointer line. `norm` is 0..1.
pub fn knob_face(size: f32, norm: f32, color: u32) -> impl IntoElement {
    let norm = norm.clamp(0.0, 1.0);
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let cx = f32::from(b.origin.x) + size / 2.0;
            let cy = f32::from(b.origin.y) + size / 2.0;
            let r = size / 2.0 - 3.0;
            let at = |rad: f32, deg: f32| {
                let a = (deg - 90.0).to_radians();
                point(px(cx + rad * a.cos()), px(cy + rad * a.sin()))
            };
            let arc = |from: f32, to: f32, width: f32, color: u32, window: &mut gpui::Window| {
                if to - from < 0.5 {
                    return;
                }
                let mut pb = PathBuilder::stroke(px(width));
                let steps = (((to - from) / 6.0).ceil() as usize).max(2);
                pb.move_to(at(r, from));
                for i in 1..=steps {
                    pb.line_to(at(r, from + (to - from) * i as f32 / steps as f32));
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgb(color));
                }
            };
            let angle = -135.0 + norm * 270.0;
            arc(-135.0, 135.0, 3.0, BORDER(), window);
            arc(-135.0, angle, 3.0, color, window);
            let cap = gpui::Bounds::centered_at(
                point(px(cx), px(cy)),
                gpui::size(px(2.0 * (r - 5.0)), px(2.0 * (r - 5.0))),
            );
            window.paint_quad(
                gpui::fill(cap, rgb(PANEL3()))
                    .corner_radii(px(r - 5.0))
                    .border_widths(px(1.))
                    .border_color(rgb(BORDER())),
            );
            let mut pb = PathBuilder::stroke(px(1.8));
            pb.move_to(at(2.0, angle));
            pb.line_to(at(r - 5.5, angle));
            if let Ok(path) = pb.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/// `.knob` with its label (and value under knobs ≥ 34 px).
pub fn knob(
    id: impl Into<ElementId>,
    size: f32,
    norm: f32,
    label: Option<SharedString>,
    value: SharedString,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .gap(px(1.))
        .cursor(gpui::CursorStyle::ResizeUpDown)
        .child(knob_face(size, norm, ACCENT()))
        .when_some(label, |d, l| {
            d.child(
                div()
                    .text_size(px(8.5))
                    .text_color(rgb(DIM()))
                    .whitespace_nowrap()
                    .child(l.to_uppercase()),
            )
        })
        .when(size >= 34.0, |d| {
            d.child(
                div()
                    .font_family(ui_font(true))
                    .text_size(px(9.))
                    .text_color(rgb(TEXT()))
                    .whitespace_nowrap()
                    .child(value),
            )
        })
}

/// `.master-meter`: green→yellow→red bar, `level` 0..1.
pub fn master_meter(level: f32) -> Div {
    let w = 90.0 * level.clamp(0.0, 1.0);
    div()
        .w(px(92.))
        .h(px(22.))
        .flex_none()
        .rounded(px(3.))
        .border_1()
        .border_color(rgb(BORDER()))
        .bg(rgb(mix(BG(), BLACK, 0.7)))
        .overflow_hidden()
        .child(div().h_full().w(px(w)).bg(linear_gradient(
            90.,
            linear_color_stop(rgb(0x22c55e), 0.),
            linear_color_stop(rgb(0xeab308), 0.76),
        )))
}

/// A column header like `.rack-title` / `.browser-head`.
#[allow(dead_code)] // used by the dialogs still being restyled
pub fn caps(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(DIM()))
        .whitespace_nowrap()
        .child(text.into().to_uppercase())
}

/// The family CSS `system-ui` / `ui-monospace` resolve to, so text matches
/// the web build: fontconfig's answer on Linux, the platform UI font elsewhere.
pub fn ui_font(mono: bool) -> SharedString {
    use std::sync::OnceLock;
    static SANS: OnceLock<SharedString> = OnceLock::new();
    static MONO: OnceLock<SharedString> = OnceLock::new();
    let (cell, generic, fallback) = if mono {
        (&MONO, "monospace", "monospace")
    } else {
        (&SANS, "system-ui", ".SystemUIFont")
    };
    cell.get_or_init(|| {
        if cfg!(target_os = "linux") {
            std::process::Command::new("fc-match")
                .args(["-f", "%{family[0]}", generic])
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .filter(|f| !f.trim().is_empty())
                .map(|f| SharedString::from(f.trim().to_string()))
                .unwrap_or_else(|| fallback.into())
        } else if mono {
            if cfg!(target_os = "macos") {
                "Menlo".into()
            } else {
                "Consolas".into()
            }
        } else {
            fallback.into()
        }
    })
    .clone()
}

/// `.led` mute/solo button (`on mute` / `on solo`).
pub fn led(id: impl Into<ElementId>, label: &'static str, on: bool, solo: bool) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(15.))
        .h(px(13.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(2.))
        .border_1()
        .text_size(px(8.))
        .font_weight(gpui::FontWeight::BOLD)
        .cursor_pointer()
        .map(|d| match (on, solo) {
            (true, true) => d
                .bg(rgb(tok::PLAYHEAD()))
                .border_color(rgb(tok::ACCENT()))
                .text_color(rgb(tok::ACCENT_TEXT())),
            (true, false) => d
                .bg(rgb(0xff6b6b))
                .border_color(rgb(tok::ACCENT()))
                .text_color(rgb(tok::WHITE)),
            _ => d
                .bg(rgb(mix(tok::BG(), tok::BLACK, 0.8)))
                .border_color(rgb(tok::BORDER()))
                .text_color(rgb(tok::DIM())),
        })
        .hover(|s| s.border_color(rgb(tok::ACCENT())))
        .child(label)
}

/// KULTURA's red: the square full stop and the offset shadow under the letters.
pub const KULTURA_RED: u32 = 0xe04a3a;
pub const KULTURA_SHADOW: u32 = 0xb3261e;

/// "Powered by KULTURA." under the app name: heavy letters with a red offset
/// shadow and a red square for the full stop, after the KULTURA wordmark.
pub fn kultura_lockup(size: f32) -> Div {
    let off = (size / 9.0).max(1.0);
    let word = |color: u32| {
        div()
            .text_size(px(size))
            .line_height(px(size + 1.))
            .font_weight(gpui::FontWeight::BLACK)
            .text_color(rgb(color))
            .child("KULTURA")
    };
    div()
        .flex()
        .items_end()
        .gap(px(size * 0.35))
        .child(
            div()
                .text_size(px(size))
                .line_height(px(size + 1.))
                .text_color(rgb(DIM()))
                .child("Powered by"),
        )
        .child(
            div()
                .flex()
                .items_end()
                .child(
                    div()
                        .relative()
                        .child(
                            word(KULTURA_SHADOW)
                                .absolute()
                                .left(px(off))
                                .top(px(off * 0.5)),
                        )
                        .child(word(TEXT()).relative()),
                )
                .child(
                    div()
                        .size(px(size * 0.42))
                        .ml(px(off))
                        .mb(px(size * 0.12))
                        .bg(rgb(KULTURA_RED)),
                ),
        )
}
