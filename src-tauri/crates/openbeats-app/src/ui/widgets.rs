//! Shared look and small building blocks.

use gpui::{
    canvas, div, fill, point, prelude::*, px, rgb, size, App, Bounds, Div, ElementId, Hsla, Pixels,
    SharedString, Stateful, TextRun, Window,
};
use std::cell::Cell;
use std::rc::Rc;

pub mod theme {
    pub const BG: u32 = 0x151516;
    pub const PANEL: u32 = 0x242426;
    pub const RAISED: u32 = 0x3a3a3e;
    pub const BORDER: u32 = 0x0d0d0e;
    pub const TEXT: u32 = 0xdcdcdf;
    pub const MUTED: u32 = 0x8b8b92;
    pub const ACCENT: u32 = 0xffa31a;
    pub const STEP_OFF: u32 = 0x2d2d30;
    pub const STEP_OFF_BEAT: u32 = 0x38383c;
    pub const PLAYHEAD: u32 = 0x4a5163;
    pub const GOOD: u32 = 0x4caf7a;
    pub const WARN: u32 = 0xe05252;
    pub const GRID_DARK: u32 = 0x1b1b1d;
    pub const GRID_LIGHT: u32 = 0x222224;
    pub const GRID_LINE: u32 = 0x2a2a2d;
    pub const GRID_BAR: u32 = 0x3f3f44;
}

pub fn hex_color(css: &str) -> u32 {
    u32::from_str_radix(css.trim_start_matches('#'), 16).unwrap_or(theme::ACCENT)
}

pub fn hsla(color: u32) -> Hsla {
    rgb(color).into()
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    // `.btn` (and `.btn.primary` when active) from src/styles.css.
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .h(px(24.))
        .px(px(9.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if active { theme::ACCENT } else { theme::BORDER }))
        .cursor_pointer()
        .whitespace_nowrap()
        .text_size(px(11.))
        .bg(rgb(if active { theme::ACCENT } else { theme::RAISED }))
        .text_color(rgb(if active { 0x1a1206 } else { theme::TEXT }))
        .when(active, |d| d.font_weight(gpui::FontWeight::SEMIBOLD))
        .hover(|s| s.border_color(rgb(theme::ACCENT)))
        .child(label.into())
}

pub fn panel() -> Div {
    div()
        .rounded(px(4.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::BORDER))
}

/// An invisible full-size canvas that records its parent's bounds, so mouse
/// handlers can turn window positions into local ones.
pub fn bounds_probe(cell: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {})
        .absolute()
        .size_full()
}

/// Paints one line of text at `origin` (top-left).
pub fn paint_label(
    window: &mut Window,
    cx: &mut App,
    text: &str,
    origin: gpui::Point<Pixels>,
    font_size: f32,
    color: u32,
) {
    if text.is_empty() {
        return;
    }
    let run = TextRun {
        len: text.len(),
        font: window.text_style().font(),
        color: hsla(color),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(font_size),
        &[run],
        None,
    );
    let _ = line.paint(origin, px(font_size + 3.), window, cx);
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(w.max(0.)), px(h.max(0.))))
}

pub fn paint_rect(window: &mut Window, x: f32, y: f32, w: f32, h: f32, color: u32) {
    window.paint_quad(fill(rect(x, y, w, h), hsla(color)));
}

pub fn f(p: Pixels) -> f32 {
    f32::from(p)
}

/// MIDI note name, C4 = 60.
pub fn note_name(pitch: i32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NAMES[pitch.rem_euclid(12) as usize],
        pitch.div_euclid(12) - 1
    )
}

pub fn is_black_key(pitch: i32) -> bool {
    matches!(pitch.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}
