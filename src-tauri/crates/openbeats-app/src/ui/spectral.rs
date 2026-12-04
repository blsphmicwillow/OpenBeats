//! Spectral editor: a clip's spectrogram on a log-frequency axis. Drag a box
//! over time and frequency, choose a gain, and apply it to the clip.

use super::app::{Drag, Studio, ValueTarget};
use super::rack::drag_value;
use super::widgets::{bounds_probe, button, f, paint_rect, panel, theme};
use gpui::{
    canvas, div, prelude::*, px, rgb, Bounds, Context, MouseButton, MouseDownEvent, Pixels,
};
use openbeats_app::clip_dsp::{clip_audio, spectrogram, ClipProcess, SpectralRegion};
use std::cell::Cell;
use std::rc::Rc;

const COLUMNS: usize = 240;
const ROWS: usize = 90;
const MIN_HZ: f64 = 20.0;
const FLOOR_DB: f32 = -100.0;

pub struct SpectralView {
    pub clip: String,
    cells: Rc<Vec<u32>>,
    duration: f64,
    nyquist: f64,
    /// Selection in 0..1 (x is time, y is from the top), corners unordered.
    pub selection: Option<(f32, f32, f32, f32)>,
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
}

/// y in 0..1 (top = high) to frequency on a log axis up to Nyquist.
pub fn y_to_hz(y: f64, nyquist: f64) -> f64 {
    MIN_HZ * (nyquist / MIN_HZ).powf(1.0 - y.clamp(0.0, 1.0))
}

fn colour(db: f32) -> u32 {
    let t = ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0);
    let stops = [
        (0.0, [8.0, 8.0, 16.0]),
        (0.35, [70.0, 20.0, 110.0]),
        (0.6, [200.0, 60.0, 80.0]),
        (0.8, [250.0, 150.0, 40.0]),
        (1.0, [255.0, 245.0, 190.0]),
    ];
    for w in stops.windows(2) {
        let ((p0, c0), (p1, c1)) = (w[0], w[1]);
        if t <= p1 {
            let k = (t - p0) / (p1 - p0);
            let ch = |i: usize| (c0[i] + (c1[i] - c0[i]) * k) as u32;
            return (ch(0) << 16) | (ch(1) << 8) | ch(2);
        }
    }
    0xfff5be
}

fn format_hz(hz: f64) -> String {
    if hz >= 1000.0 {
        format!("{:.*} kHz", if hz >= 10_000.0 { 0 } else { 1 }, hz / 1000.0)
    } else {
        format!("{} Hz", hz.round())
    }
}

impl Studio {
    pub fn open_spectral(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_audio.clone() else {
            return;
        };
        let project = self.project.clone();
        self.status = self.tr("Analysing…");
        cx.spawn(async move |this, cx| {
            let clip = id.clone();
            let built = cx
                .background_executor()
                .spawn(async move {
                    let audio = clip_audio(&project, &clip)?;
                    let s = spectrogram(&audio, COLUMNS);
                    let nyquist = s.sample_rate as f64 / 2.0;
                    let mut cells = vec![0u32; s.columns * ROWS];
                    for row in 0..ROWS {
                        // Highest of the bins this log row spans.
                        let hz_top = y_to_hz(row as f64 / ROWS as f64, nyquist);
                        let hz_bottom = y_to_hz((row + 1) as f64 / ROWS as f64, nyquist);
                        let bin = |hz: f64| ((hz / nyquist) * s.rows as f64) as usize;
                        let (lo, hi) =
                            (bin(hz_bottom).min(s.rows - 1), bin(hz_top).min(s.rows - 1));
                        for c in 0..s.columns {
                            let db = (lo..=hi)
                                .map(|r| s.data[c * s.rows + r])
                                .fold(-120f32, f32::max);
                            cells[row * s.columns + c] = colour(db);
                        }
                    }
                    Ok::<_, String>((cells, s.columns, s.duration_sec, nyquist))
                })
                .await;
            this.update(cx, |s, cx| {
                match built {
                    Ok((cells, _, duration, nyquist)) => {
                        s.spectral = Some(SpectralView {
                            clip: id,
                            cells: Rc::new(cells),
                            duration,
                            nyquist,
                            selection: None,
                            bounds: Rc::new(Cell::new(Bounds::default())),
                        });
                        s.status = "".into();
                    }
                    Err(e) => s.status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Normalised position inside the spectrogram.
    pub fn spectral_point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let b = self.spectral.as_ref()?.bounds.get();
        let (w, h) = (f(b.size.width), f(b.size.height));
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        Some((
            ((x - f(b.origin.x)) / w).clamp(0.0, 1.0),
            ((y - f(b.origin.y)) / h).clamp(0.0, 1.0),
        ))
    }

    fn spectral_region(&self) -> Option<SpectralRegion> {
        let v = self.spectral.as_ref()?;
        let (x0, y0, x1, y1) = v.selection?;
        Some(SpectralRegion {
            start_sec: x0.min(x1) as f64 * v.duration,
            end_sec: x0.max(x1) as f64 * v.duration,
            low_hz: y_to_hz(y0.max(y1) as f64, v.nyquist),
            high_hz: y_to_hz(y0.min(y1) as f64, v.nyquist),
            gain_db: self.ui_value("spectral_gain"),
        })
    }

    pub fn render_spectral(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let v = self.spectral.as_ref()?;
        if self.selected_audio.as_deref() != Some(v.clip.as_str()) {
            return None;
        }
        let cells = v.cells.clone();
        let selection = v.selection;
        let region = self.spectral_region();
        let gain = self.ui_value("spectral_gain");
        let info = region.as_ref().map_or_else(
            || {
                self.tr("Drag over the spectrogram to pick a time and frequency range.")
                    .to_string()
            },
            |r| {
                format!(
                    "{:.2}–{:.2} s · {} – {}",
                    r.start_sec,
                    r.end_sec,
                    format_hz(r.low_hz),
                    format_hz(r.high_hz)
                )
            },
        );
        Some(
            panel()
                .p_2()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .relative()
                        .h(px(200.))
                        .w_full()
                        .child(bounds_probe(v.bounds.clone()))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    let (ox, oy) = (f(bounds.origin.x), f(bounds.origin.y));
                                    let (w, h) = (f(bounds.size.width), f(bounds.size.height));
                                    let (cw, rh) = (w / COLUMNS as f32, h / ROWS as f32);
                                    let cols = cells.len() / ROWS;
                                    for row in 0..ROWS {
                                        for c in 0..cols {
                                            paint_rect(
                                                window,
                                                ox + c as f32 * cw,
                                                oy + row as f32 * rh,
                                                cw + 0.5,
                                                rh + 0.5,
                                                cells[row * cols + c],
                                            );
                                        }
                                    }
                                    if let Some((x0, y0, x1, y1)) = selection {
                                        let (l, r) = (x0.min(x1) * w, x0.max(x1) * w);
                                        let (t, b) = (y0.min(y1) * h, y0.max(y1) * h);
                                        for (x, y, bw, bh) in [
                                            (l, t, r - l, 1.0),
                                            (l, b, r - l, 1.0),
                                            (l, t, 1.0, b - t),
                                            (r, t, 1.0, b - t),
                                        ] {
                                            paint_rect(
                                                window,
                                                ox + x,
                                                oy + y,
                                                bw.max(1.0),
                                                bh.max(1.0),
                                                theme::TEXT(),
                                            );
                                        }
                                    }
                                },
                            )
                            .size_full(),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|s, ev: &MouseDownEvent, _, cx| {
                                if let Some((x, y)) =
                                    s.spectral_point(f(ev.position.x), f(ev.position.y))
                                {
                                    if let Some(v) = s.spectral.as_mut() {
                                        v.selection = Some((x, y, x, y));
                                    }
                                    s.drag = Some(Drag::SpectralBox);
                                    cx.notify();
                                }
                            }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(rgb(theme::MUTED())).child(info))
                        .child(div().flex_1())
                        .child(self.tr("Gain"))
                        .child(drag_value(
                            self,
                            "sp-gain",
                            format!("{gain:+.0} dB"),
                            ValueTarget::Ui("spectral_gain"),
                            0.2,
                            (-60.0, 12.0),
                            cx,
                        ))
                        .child(
                            button("sp-apply", self.tr("Apply to clip"), false)
                                .when(region.is_none() || self.processing, |b| b.opacity(0.4))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(r) = s.spectral_region() {
                                        s.process_clip(ClipProcess::Spectral(r), cx);
                                        s.spectral = None;
                                    }
                                })),
                        ),
                ),
        )
    }
}
