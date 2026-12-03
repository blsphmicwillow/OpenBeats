//! Analyzer tab: master spectrum with peak hold, a stereo field view and
//! BS.1770 loudness, sample peaks and correlation. Measures while playing.

use super::app::Studio;
use super::widgets::{button, f, paint_rect, panel, theme};
use gpui::{canvas, div, prelude::*, px, rgb, Context, SharedString};
use openbeats_app::analyzer::{correlation, peak_db, spectrum_db, split, LoudnessMeter};
use std::rc::Rc;
use std::time::{Duration, Instant};

const BANDS: usize = 96;
const FLOOR_DB: f64 = -90.0;
/// Spectrum fall per 100 ms tick, so peaks read before they drop away.
const FALL_DB: f64 = 3.0;

pub struct AnalyzerState {
    meter: LoudnessMeter,
    peak_l: f64,
    peak_r: f64,
    corr: f64,
    spectrum: Vec<f64>,
    peaks: Vec<f64>,
    scope: Rc<(Vec<f32>, Vec<f32>)>,
    pub stereo: bool,
    last: Instant,
}

impl Default for AnalyzerState {
    fn default() -> Self {
        Self {
            meter: LoudnessMeter::default(),
            peak_l: f64::NEG_INFINITY,
            peak_r: f64::NEG_INFINITY,
            corr: 0.0,
            spectrum: vec![FLOOR_DB; BANDS],
            peaks: vec![FLOOR_DB; BANDS],
            scope: Rc::new((Vec::new(), Vec::new())),
            stereo: false,
            last: Instant::now(),
        }
    }
}

impl AnalyzerState {
    pub fn reset(&mut self) {
        let stereo = self.stereo;
        *self = Self {
            stereo,
            ..Self::default()
        };
    }

    /// Takes one 400 ms block of the master, at most every 100 ms.
    pub fn tick(&mut self, block: Option<(f32, Vec<f32>)>) {
        if self.last.elapsed() < Duration::from_millis(100) {
            return;
        }
        self.last = Instant::now();
        let Some((sr, data)) = block else { return };
        let (left, right) = split(&data);
        if left.len() < 1024 {
            return;
        }
        self.meter.push(&left, &right, sr);
        let hop = left.len().min((sr * 0.1).round() as usize);
        let (l, r) = (&left[left.len() - hop..], &right[right.len() - hop..]);
        self.peak_l = self.peak_l.max(peak_db(l));
        self.peak_r = self.peak_r.max(peak_db(r));
        self.corr = correlation(l, r);
        let mid: Vec<f32> = left
            .iter()
            .zip(&right)
            .map(|(a, b)| (a + b) * 0.5)
            .collect();
        for (i, v) in spectrum_db(&mid, sr, BANDS).into_iter().enumerate() {
            self.spectrum[i] = v.max(FLOOR_DB).max(self.spectrum[i] - FALL_DB);
            self.peaks[i] = self.spectrum[i].max(self.peaks[i] - 0.4);
        }
        self.scope = Rc::new((left, right));
    }
}

fn fmt(v: f64) -> String {
    if v.is_finite() {
        format!("{v:.1}")
    } else {
        "-∞".into()
    }
}

impl Studio {
    pub fn render_analyzer(&self, cx: &Context<Self>) -> impl IntoElement {
        let a = &self.analyzer;
        let stereo = a.stereo;
        let (spectrum, peaks, scope) = (a.spectrum.clone(), a.peaks.clone(), a.scope.clone());
        let graph = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let (ox, oy) = (f(bounds.origin.x), f(bounds.origin.y));
                let (w, h) = (f(bounds.size.width), f(bounds.size.height));
                if stereo {
                    let (cxp, cyp) = (ox + w / 2.0, oy + h / 2.0);
                    let r = w.min(h) / 2.0 - 8.0;
                    paint_rect(window, cxp, cyp - r, 1.0, 2.0 * r, theme::BORDER);
                    paint_rect(window, cxp - r, cyp, 2.0 * r, 1.0, theme::BORDER);
                    let (left, right) = (&scope.0, &scope.1);
                    let n = left.len().min(4096);
                    // Mid up, side across: a mono signal is a vertical line.
                    for i in left.len() - n..left.len() {
                        let side = (right[i] - left[i]) * std::f32::consts::FRAC_1_SQRT_2;
                        let mid = (left[i] + right[i]) * std::f32::consts::FRAC_1_SQRT_2;
                        paint_rect(
                            window,
                            cxp + side * r,
                            cyp - mid * r,
                            1.2,
                            1.2,
                            theme::ACCENT,
                        );
                    }
                } else {
                    let y = |db: f64| h - ((db.max(FLOOR_DB) - FLOOR_DB) / -FLOOR_DB) as f32 * h;
                    for db in [-12.0, -24.0, -48.0, -72.0] {
                        paint_rect(window, ox, oy + y(db), w, 1.0, theme::GRID_LINE);
                    }
                    for hz in [100.0f32, 1000.0, 10000.0] {
                        let x = (hz / 20.0).ln() / 1000f32.ln() * w;
                        paint_rect(window, ox + x, oy, 1.0, h, theme::GRID_LINE);
                    }
                    let bw = w / BANDS as f32;
                    for (i, v) in spectrum.iter().enumerate() {
                        let top = y(*v);
                        paint_rect(
                            window,
                            ox + i as f32 * bw,
                            oy + top,
                            (bw - 1.0).max(1.0),
                            h - top,
                            theme::PLAYHEAD,
                        );
                    }
                    for (i, v) in peaks.iter().enumerate() {
                        paint_rect(
                            window,
                            ox + i as f32 * bw,
                            oy + y(*v),
                            (bw - 1.0).max(1.0),
                            2.0,
                            theme::ACCENT,
                        );
                    }
                }
            },
        )
        .size_full();
        let clip = |v: f64| if v >= -0.1 { theme::WARN } else { theme::TEXT };
        let stat = |label: SharedString, value: SharedString, color: u32| {
            div()
                .flex()
                .flex_col()
                .child(div().text_xs().text_color(rgb(theme::MUTED)).child(label))
                .child(div().text_color(rgb(color)).child(value))
        };
        let m = &a.meter;
        panel()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_color(rgb(theme::TEXT))
                            .child(self.tr("Master analyzer")),
                    )
                    .child(
                        button("an-spec", self.tr("Spectrum"), !stereo).on_click(cx.listener(
                            |s, _, _, cx| {
                                s.analyzer.stereo = false;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        button("an-stereo", self.tr("Stereo"), stereo).on_click(cx.listener(
                            |s, _, _, cx| {
                                s.analyzer.stereo = true;
                                cx.notify();
                            },
                        )),
                    )
                    .child(div().flex_1())
                    .child(
                        button("an-reset", self.tr("Reset"), false).on_click(cx.listener(
                            |s, _, _, cx| {
                                s.analyzer.reset();
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(160.))
                    .bg(rgb(theme::BG))
                    .rounded_sm()
                    .child(graph),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(stat(
                        self.tr("Momentary"),
                        format!("{} LUFS", fmt(m.momentary())).into(),
                        theme::TEXT,
                    ))
                    .child(stat(
                        self.tr("Short-term"),
                        format!("{} LUFS", fmt(m.short_term())).into(),
                        theme::TEXT,
                    ))
                    .child(stat(
                        self.tr("Integrated"),
                        format!("{} LUFS", fmt(m.integrated())).into(),
                        theme::TEXT,
                    ))
                    .child(stat(
                        self.tr("Sample peak"),
                        format!("L {} · R {} dBFS", fmt(a.peak_l), fmt(a.peak_r)).into(),
                        clip(a.peak_l.max(a.peak_r)),
                    ))
                    .child(stat(
                        self.tr("Correlation"),
                        format!("{:.2}", a.corr).into(),
                        if a.corr < 0.0 {
                            theme::WARN
                        } else {
                            theme::TEXT
                        },
                    )),
            )
            .child(div().text_xs().text_color(rgb(theme::MUTED)).child(self.tr(
                "Measures while the transport plays. Loudness follows ITU-R BS.1770 / EBU R128.",
            )))
    }
}
