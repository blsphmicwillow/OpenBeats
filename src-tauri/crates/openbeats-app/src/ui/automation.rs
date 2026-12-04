//! `.automation-rack` under the mixer (`AutomationEditor` in `Mixer.tsx`):
//! a volume or pan lane for the selected strip with draggable points,
//! presets and per-segment curves.

use super::app::{Drag, Studio};
use super::style::{self, alpha, tok};
use super::widgets::{f, paint_label};
use gpui::{
    canvas, div, point, prelude::*, px, quad, rgb, size, BorderStyle, Bounds, Context, MouseButton,
    MouseDownEvent, PathBuilder, Pixels, SharedString,
};
use openbeats_app::automation::{self as auto, Preset, CURVES, TARGETS};
use openbeats_app::model::{uid, AutomationPoint};

const LANE_H: f32 = 92.;
const PAD: f32 = 8.;

/// Maps between lane pixels and (step, value).
struct Lane {
    b: Bounds<Pixels>,
    length: f64,
    min: f64,
    max: f64,
}

impl Lane {
    fn x(&self, step: f64) -> f32 {
        let w = f(self.b.size.width) - PAD * 2.;
        f(self.b.origin.x) + PAD + (step.clamp(0., self.length) / self.length.max(1.)) as f32 * w
    }
    fn y(&self, v: f64) -> f32 {
        let h = f(self.b.size.height) - PAD * 2.;
        let v = v.clamp(self.min, self.max);
        f(self.b.origin.y) + PAD + ((self.max - v) / (self.max - self.min)) as f32 * h
    }
    fn at(&self, x: f32, y: f32) -> (f64, f64) {
        let (w, h) = (
            f(self.b.size.width) - PAD * 2.,
            f(self.b.size.height) - PAD * 2.,
        );
        let lx = (x - f(self.b.origin.x) - PAD) / w.max(1.);
        let ly = (y - f(self.b.origin.y) - PAD) / h.max(1.);
        let step = (lx as f64 * self.length).round().clamp(0., self.length);
        let value = (self.max - ly as f64 * (self.max - self.min)).clamp(self.min, self.max);
        (step, value)
    }
}

impl Studio {
    fn auto_lane(&self) -> Lane {
        let (min, max) = auto::range(self.auto_target);
        Lane {
            b: self.auto_bounds.get(),
            length: self.project.automation_length() as f64,
            min,
            max,
        }
    }

    fn auto_points(&self) -> Vec<AutomationPoint> {
        self.project
            .lane_points(self.selected_strip, self.auto_target)
    }

    fn set_auto_points(&mut self, points: Vec<AutomationPoint>, cx: &mut Context<Self>) {
        let (sid, target) = (self.selected_strip, self.auto_target);
        let key = format!("auto:{sid}:{target}");
        self.edit(Some(&key), cx, move |p| p.set_lane(sid, target, &points));
    }

    /// Dragging a point: it follows the pointer on the 16th grid.
    pub(crate) fn auto_drag(&mut self, id: &str, x: f32, y: f32, cx: &mut Context<Self>) {
        let (step, value) = self.auto_lane().at(x, y);
        let mut pts = self.auto_points();
        for p in pts.iter_mut().filter(|p| auto::point_id(p) == id) {
            p.step = step;
            p.value = value;
        }
        // Keep the dragged point when it lands on another point's step.
        pts.sort_by_key(|p| auto::point_id(p) == id);
        self.set_auto_points(pts, cx);
    }

    fn auto_hit(&self, x: f32, y: f32) -> Option<String> {
        let lane = self.auto_lane();
        self.auto_points()
            .iter()
            .find(|p| (lane.x(p.step) - x).hypot(lane.y(p.value) - y) <= 8.)
            .map(auto::point_id)
    }

    pub(crate) fn render_automation(&self, cx: &Context<Self>) -> impl IntoElement {
        let sid = self.selected_strip;
        let target = self.auto_target;
        let points = self.auto_points();
        let strip = self.project.strips.iter().find(|s| s.id == sid);
        let fallback = strip
            .map(|s| if target == "pan" { s.pan } else { s.gain })
            .unwrap_or(0.8);
        let length = self.project.automation_length();
        let bar_steps = self.project.beats_per_bar.max(1) * 4;
        let selected = self
            .auto_selected
            .as_ref()
            .and_then(|id| points.iter().position(|p| &auto::point_id(p) == id));
        let editable = selected.filter(|&i| i + 1 < points.len());
        let sel_curve = selected
            .map(|i| auto::curve(&points[i]))
            .unwrap_or("linear");

        let note = |t: SharedString| {
            div()
                .text_size(px(9.5))
                .text_color(rgb(tok::DIM()))
                .child(t)
        };
        let lbl = |t: SharedString| {
            div()
                .text_size(px(9.))
                .text_color(rgb(tok::DIM()))
                .child(t.to_uppercase())
        };
        let flat = |id: SharedString, label: SharedString, active: bool, enabled: bool| {
            style::tbtn_small(id)
                .child(label)
                .when(active, |b| {
                    b.bg(rgb(style::mix(tok::ACCENT(), tok::PANEL3(), 0.22)))
                        .border_color(rgb(tok::ACCENT()))
                        .text_color(rgb(tok::TEXT()))
                })
                .when(!enabled, |b| b.opacity(0.45))
        };

        let strip_name = if sid == 0 {
            self.tr("Master").to_string()
        } else {
            strip
                .map(|s| format!("{sid}. {}", s.name))
                .unwrap_or_default()
        };
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(22.))
            .child(
                div()
                    .text_size(px(10.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(tok::ACCENT()))
                    .child(self.tr("Automation").to_uppercase()),
            )
            .child(note(strip_name.into()))
            .child(div().flex().gap(px(2.)).children(TARGETS.iter().map(|&t| {
                flat(
                    format!("auto-t-{t}").into(),
                    if t == "pan" {
                        self.tr("pan")
                    } else {
                        self.tr("volume")
                    },
                    t == target,
                    true,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.auto_target = t;
                    this.auto_selected = None;
                    cx.notify();
                }))
            })))
            .child(
                div()
                    .text_size(px(9.))
                    .px(px(5.))
                    .py(px(2.))
                    .border_1()
                    .border_color(rgb(style::mix(tok::ACCENT(), tok::BORDER(), 0.4)))
                    .rounded(px(3.))
                    .text_color(rgb(tok::ACCENT()))
                    .whitespace_nowrap()
                    .child(if target == "pan" {
                        self.tr("Saved, not played yet")
                    } else {
                        self.tr("Native engine")
                    }),
            )
            .child(
                flat(
                    "auto-clear".into(),
                    self.tr("Clear lane"),
                    false,
                    !points.is_empty(),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.auto_selected = None;
                    this.set_auto_points(Vec::new(), cx);
                })),
            );

        let bounds = self.auto_bounds.clone();
        let pts = points.clone();
        let sel_id = self.auto_selected.clone();
        let lane = canvas(
            move |b, _, _| bounds.set(b),
            move |b, _, window, cx| {
                let (min, max) = auto::range(target);
                let lane = Lane {
                    b,
                    length: length as f64,
                    min,
                    max,
                };
                let (ox, oy) = (f(b.origin.x), f(b.origin.y));
                let (w, h) = (f(b.size.width), f(b.size.height));
                // 23 px grid rows, as in the web lane's background.
                let mut gy = oy + 23.;
                while gy < oy + h {
                    window.paint_quad(gpui::fill(
                        Bounds::new(point(px(ox), px(gy)), size(px(w), px(1.))),
                        rgb(tok::BORDER()),
                    ));
                    gy += 23.;
                }
                // Dashed line at the strip's own fader/pan value.
                let fy = lane.y(fallback);
                let mut dx = ox + PAD;
                while dx < ox + w - PAD {
                    window.paint_quad(gpui::fill(
                        Bounds::new(
                            point(px(dx), px(fy)),
                            size(px(3f32.min(ox + w - PAD - dx)), px(1.)),
                        ),
                        rgb(tok::BORDER()),
                    ));
                    dx += 7.;
                }
                if !pts.is_empty() {
                    let mut line: Vec<(f32, f32)> =
                        vec![(lane.x(pts[0].step), lane.y(pts[0].value))];
                    for pair in pts.windows(2) {
                        let (l, r) = (&pair[0], &pair[1]);
                        match auto::curve(l) {
                            "hold" => {
                                line.push((lane.x(r.step), lane.y(l.value)));
                                line.push((lane.x(r.step), lane.y(r.value)));
                            }
                            "smooth" => {
                                for i in 1..=16 {
                                    let t = i as f64 / 16.;
                                    let v = l.value + (r.value - l.value) * (t * t * (3. - 2. * t));
                                    line.push((lane.x(l.step + (r.step - l.step) * t), lane.y(v)));
                                }
                            }
                            _ => line.push((lane.x(r.step), lane.y(r.value))),
                        }
                    }
                    let base = oy + h - PAD;
                    let mut fill = PathBuilder::fill();
                    fill.move_to(point(px(line[0].0), px(base)));
                    for &(x, y) in &line {
                        fill.line_to(point(px(x), px(y)));
                    }
                    fill.line_to(point(px(line[line.len() - 1].0), px(base)));
                    fill.close();
                    if let Ok(path) = fill.build() {
                        window.paint_path(path, alpha(tok::ACCENT(), 0.12));
                    }
                    let mut stroke = PathBuilder::stroke(px(2.));
                    stroke.move_to(point(px(line[0].0), px(line[0].1)));
                    for &(x, y) in &line[1..] {
                        stroke.line_to(point(px(x), px(y)));
                    }
                    if let Ok(path) = stroke.build() {
                        window.paint_path(path, rgb(tok::ACCENT()));
                    }
                    for p in &pts {
                        let (cx_, cy) = (lane.x(p.step), lane.y(p.value));
                        let r = if sel_id.as_deref() == Some(&auto::point_id(p)) {
                            7.
                        } else {
                            6.
                        };
                        window.paint_quad(quad(
                            Bounds::new(
                                point(px(cx_ - r), px(cy - r)),
                                size(px(r * 2.), px(r * 2.)),
                            ),
                            px(r),
                            rgb(tok::ACCENT()),
                            px(2.),
                            rgb(tok::BG()),
                            BorderStyle::Solid,
                        ));
                    }
                }
                paint_label(
                    window,
                    cx,
                    "1",
                    point(px(ox + PAD), px(oy + h - 12.)),
                    9.,
                    tok::DIM(),
                );
                let end = length.to_string();
                let ew = end.len() as f32 * 5.5;
                paint_label(
                    window,
                    cx,
                    &end,
                    point(px(ox + w - PAD - ew), px(oy + h - 12.)),
                    9.,
                    tok::DIM(),
                );
            },
        )
        .size_full();

        let lane_box = div()
            .id("auto-lane")
            .relative()
            .w_full()
            .h(px(LANE_H))
            .mt(px(3.))
            .bg(alpha(tok::BG(), 0.55))
            .border_1()
            .border_color(rgb(tok::BORDER()))
            .rounded(px(3.))
            .overflow_hidden()
            .cursor_crosshair()
            .child(lane)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    let (x, y) = (f(ev.position.x), f(ev.position.y));
                    if let Some(id) = this.auto_hit(x, y) {
                        this.auto_selected = Some(id.clone());
                        this.drag = Some(Drag::AutoPoint { id });
                        cx.notify();
                        return;
                    }
                    let (step, value) = this.auto_lane().at(x, y);
                    let id = uid("ap");
                    let mut pts = this.auto_points();
                    pts.push(auto::point(&id, step, value, "linear"));
                    this.auto_selected = Some(id);
                    this.set_auto_points(pts, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    let Some(id) = this.auto_hit(f(ev.position.x), f(ev.position.y)) else {
                        return;
                    };
                    if this.auto_selected.as_deref() == Some(&id) {
                        this.auto_selected = None;
                    }
                    let pts: Vec<_> = this
                        .auto_points()
                        .into_iter()
                        .filter(|p| auto::point_id(p) != id)
                        .collect();
                    this.set_auto_points(pts, cx);
                }),
            );

        let presets = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .min_h(px(22.))
            .child(lbl(self.tr("Preset")))
            .children(Preset::ALL.into_iter().map(|pr| {
                let label = match pr {
                    Preset::FadeIn => self.tr("Fade in · 4 bars"),
                    Preset::Tremolo => self.tr("Tremolo · 1/8"),
                    Preset::Ducking => self.tr("Ducking · 1/4"),
                };
                let ok = pr.applies_to(target);
                flat(format!("auto-p-{pr:?}").into(), label, false, ok).when(ok, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| {
                        let pts = auto::preset(this.auto_target, pr, length, bar_steps);
                        this.auto_selected = None;
                        this.set_auto_points(pts, cx);
                    }))
                })
            }))
            .child(note(self.tr("replaces lane · tempo-synced")));

        let segments = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .min_h(px(22.))
            .child(lbl(self.tr("Segment")))
            .children(CURVES.into_iter().map(|c| {
                let label = match c {
                    "hold" => self.tr("hold"),
                    "smooth" => self.tr("smooth"),
                    _ => self.tr("linear"),
                };
                flat(
                    format!("auto-c-{c}").into(),
                    label,
                    editable.is_some() && sel_curve == c,
                    editable.is_some(),
                )
                .when_some(editable, |b, i| {
                    let id = auto::point_id(&points[i]);
                    b.on_click(cx.listener(move |this, _, _, cx| {
                        let mut pts = this.auto_points();
                        for p in pts.iter_mut().filter(|p| auto::point_id(p) == id) {
                            p.curve = Some(c.to_string());
                        }
                        this.set_auto_points(pts, cx);
                    }))
                })
            }))
            .child(note(match editable {
                Some(i) => self.trf(
                    "point {from} → {to}",
                    &[
                        ("from", points[i].step.to_string()),
                        ("to", points[i + 1].step.to_string()),
                    ],
                ),
                None => self.tr("select a point to edit its outgoing segment"),
            }));

        let readout = if points.is_empty() {
            self.tr("Click the lane to add a point")
        } else {
            self.trf(
                "{count} points · {range} · {curve} segment",
                &[
                    ("count", points.len().to_string()),
                    (
                        "range",
                        if target == "pan" { "L/R" } else { "0–125%" }.to_string(),
                    ),
                    ("curve", sel_curve.to_string()),
                ],
            )
        };

        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            .border_t_1()
            .border_color(rgb(tok::BORDER()))
            .bg(rgb(style::mix(tok::ACCENT(), tok::PANEL2(), 0.05)))
            .px(px(7.))
            .pt(px(5.))
            .pb(px(6.))
            .child(head)
            .child(lane_box)
            .child(presets)
            .child(segments)
            .child(note(readout))
            .child(note(self.tr(
                "Volume ramps play in the native engine and in exports. Pan lanes are saved with the project but not played yet.",
            )))
    }
}
