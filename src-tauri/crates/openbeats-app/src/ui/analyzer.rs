//! Analyzer tab: master spectrum with peak hold, a stereo field view and
//! BS.1770 loudness, sample peaks and correlation. Measures while playing.

use super::app::Studio;
use super::style::{self, tok};
use super::widgets::{button, f, paint_rect, theme};
use gpui::{canvas, div, prelude::*, px, rgb, Context, PathPromptOptions, SharedString};
use openbeats_app::analyzer::{correlation, peak_db, spectrum_db, split, LoudnessMeter};
use openbeats_app::reference::{self, gain_db, match_gain};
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
    fn load_reference(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let loaded = cx
                .background_executor()
                .spawn(async move { reference::load(&path) })
                .await;
            this.update(cx, |s, cx| {
                match loaded {
                    Ok(r) => {
                        s.reference = Some(r);
                        s.measure_mix(cx);
                    }
                    Err(e) => s.status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Renders the song offline and measures its loudness for matching.
    fn measure_mix(&mut self, cx: &mut Context<Self>) {
        let project = self.project.clone();
        self.reference_measuring = true;
        cx.spawn(async move |this, cx| {
            let measured = cx
                .background_executor()
                .spawn(async move { reference::mix_lufs(&project) })
                .await;
            this.update(cx, |s, cx| {
                s.reference_measuring = false;
                s.reference_mix = measured.ok().flatten();
                if s.reference_mix.is_none() {
                    s.status = s.tr("The mix is silent, so the reference plays at its own level");
                }
                s.push_playback();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn set_reference_b(&mut self, b: bool, cx: &mut Context<Self>) {
        self.reference_b = b && self.reference.is_some();
        self.push_playback();
        cx.notify();
    }

    fn render_reference(&self, cx: &Context<Self>) -> impl IntoElement {
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(10.))
            .gap_y(px(6.))
            .px(px(10.))
            .py(px(8.))
            .border_t_1()
            .border_color(rgb(tok::BORDER()));
        let Some(r) = &self.reference else {
            return row
                .child(
                    div()
                        .flex_1()
                        .min_w(px(180.))
                        .text_size(px(10.5))
                        .text_color(rgb(theme::MUTED()))
                        .child(self.tr(
                        "Compare your mix with a finished song, in sync and at the same loudness.",
                    )),
                )
                .child(
                    style::btn_ghost_small("ref-load", self.tr("Load reference…"))
                        .on_click(cx.listener(|s, _, _, cx| s.load_reference(cx))),
                );
        };
        let lufs = |v: Option<f64>| v.map_or("—".to_string(), |v| format!("{v:.1} LUFS"));
        let mix = if self.reference_measuring {
            self.tr("measuring…").to_string()
        } else {
            lufs(self.reference_mix)
        };
        let matched = self.reference_match;
        row.child(
            button(
                "ref-a",
                format!("A · {}", self.tr("Mix")),
                !self.reference_b,
            )
            .on_click(cx.listener(|s, _, _, cx| s.set_reference_b(false, cx))),
        )
        .child(
            button(
                "ref-b",
                format!("B · {}", self.tr("Reference")),
                self.reference_b,
            )
            .on_click(cx.listener(|s, _, _, cx| s.set_reference_b(true, cx))),
        )
        .child(div().child(r.file.name.clone()))
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::MUTED()))
                .child(format!(
                    "{} {} · {} {}",
                    self.tr("Reference"),
                    lufs(r.lufs),
                    self.tr("Mix"),
                    mix
                )),
        )
        .child(
            button(
                "ref-match",
                if matched {
                    format!(
                        "{} {}",
                        self.tr("Match loudness"),
                        gain_db(match_gain(r.lufs, self.reference_mix))
                    )
                } else {
                    self.tr("Match loudness").to_string()
                },
                matched,
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.reference_match = !s.reference_match;
                s.push_playback();
                cx.notify();
            })),
        )
        .child(
            button("ref-measure", self.tr("Re-measure mix"), false)
                .when(self.reference_measuring, |b| b.opacity(0.4))
                .on_click(cx.listener(|s, _, _, cx| {
                    if !s.reference_measuring {
                        s.measure_mix(cx)
                    }
                })),
        )
        .child(
            button("ref-clear", "✕", false).on_click(cx.listener(|s, _, _, cx| {
                s.reference = None;
                s.set_reference_b(false, cx);
            })),
        )
    }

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
                    paint_rect(window, cxp, cyp - r, 1.0, 2.0 * r, theme::BORDER());
                    paint_rect(window, cxp - r, cyp, 2.0 * r, 1.0, theme::BORDER());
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
                            theme::ACCENT(),
                        );
                    }
                } else {
                    let y = |db: f64| h - ((db.max(FLOOR_DB) - FLOOR_DB) / -FLOOR_DB) as f32 * h;
                    for db in [-12.0, -24.0, -48.0, -72.0] {
                        paint_rect(window, ox, oy + y(db), w, 1.0, theme::GRID_LINE());
                    }
                    for hz in [100.0f32, 1000.0, 10000.0] {
                        let x = (hz / 20.0).ln() / 1000f32.ln() * w;
                        paint_rect(window, ox + x, oy, 1.0, h, theme::GRID_LINE());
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
                            theme::PLAYHEAD(),
                        );
                    }
                    for (i, v) in peaks.iter().enumerate() {
                        paint_rect(
                            window,
                            ox + i as f32 * bw,
                            oy + y(*v),
                            (bw - 1.0).max(1.0),
                            2.0,
                            theme::ACCENT(),
                        );
                    }
                }
            },
        )
        .size_full();
        let clip = |v: f64| {
            if v >= -0.1 {
                theme::WARN
            } else {
                theme::TEXT()
            }
        };
        let stat = |label: SharedString, value: SharedString, color: u32| {
            div()
                .w(gpui::relative(0.3))
                .min_w(px(120.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(theme::MUTED()))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgb(color))
                        .child(value),
                )
        };
        let seg = |id: &'static str, label: SharedString, on: bool| {
            div()
                .id(id)
                .px(px(9.))
                .py(px(3.))
                .text_size(px(12.))
                .cursor_pointer()
                .text_color(rgb(if on { tok::TEXT() } else { tok::DIM() }))
                .when(on, |d| d.bg(rgb(tok::PANEL3())))
                .child(label)
        };
        let m = &a.meter;
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(self.tr("Master analyzer")),
                    )
                    .child(
                        div()
                            .flex()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgb(tok::BORDER()))
                            .overflow_hidden()
                            .child(seg("an-spec", self.tr("Spectrum"), !stereo).on_click(cx.listener(
                                |s, _, _, cx| {
                                    s.analyzer.stereo = false;
                                    cx.notify();
                                },
                            )))
                            .child(seg("an-stereo", self.tr("Stereo"), stereo).on_click(cx.listener(
                                |s, _, _, cx| {
                                    s.analyzer.stereo = true;
                                    cx.notify();
                                },
                            ))),
                    )
                    .child(div().flex_1())
                    .child(style::btn_ghost_small("an-reset", self.tr("Reset")).on_click(cx.listener(
                        |s, _, _, cx| {
                            s.analyzer.reset();
                            cx.notify();
                        },
                    )))
                    .child(
                        style::btn_ghost_small("an-close", "")
                            .px(px(6.))
                            .child(style::icon("close", 11., tok::TEXT()))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.show_analyzer = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .h(px(170.))
                    .bg(rgb(theme::BG()))
                    .rounded(px(6.))
                    .overflow_hidden()
                    .child(graph),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .gap_y(px(6.))
                    .child(stat(
                        self.tr("Momentary"),
                        format!("{} LUFS", fmt(m.momentary())).into(),
                        theme::TEXT(),
                    ))
                    .child(stat(
                        self.tr("Short-term"),
                        format!("{} LUFS", fmt(m.short_term())).into(),
                        theme::TEXT(),
                    ))
                    .child(stat(
                        self.tr("Integrated"),
                        format!("{} LUFS", fmt(m.integrated())).into(),
                        theme::TEXT(),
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
                            theme::TEXT()
                        },
                    )),
            )
            .child(self.render_reference(cx))
            .child(div().text_size(px(11.)).text_color(rgb(theme::MUTED())).child(self.tr(
                "Measures while the transport plays. Loudness follows ITU-R BS.1770 / EBU R128.",
            )))
    }
}
