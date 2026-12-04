//! Strip automation lanes (`model/automation.ts`): volume and pan points in
//! 16th steps, with linear, hold and smooth segments, plus tempo-synced presets.

use crate::model::{AutomationLane, AutomationPoint, Project};
use serde_json::{Map, Value};

pub const TARGETS: [&str; 2] = ["volume", "pan"];
pub const CURVES: [&str; 3] = ["linear", "hold", "smooth"];

/// Safe range of a target: pan is -1..1, volume 0..1.25.
pub fn range(target: &str) -> (f64, f64) {
    if target == "pan" {
        (-1.0, 1.0)
    } else {
        (0.0, 1.25)
    }
}

pub fn clamp(target: &str, value: f64) -> f64 {
    let (min, max) = range(target);
    if !value.is_finite() {
        return if target == "pan" { 0.0 } else { 0.8 };
    }
    value.clamp(min, max)
}

pub fn point_id(p: &AutomationPoint) -> String {
    p.extra
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("ap_{}", p.step.round()))
}

pub fn curve(p: &AutomationPoint) -> &str {
    match p.curve.as_deref() {
        Some("hold") => "hold",
        Some("smooth") => "smooth",
        _ => "linear",
    }
}

pub fn point(id: &str, step: f64, value: f64, curve: &str) -> AutomationPoint {
    let mut extra = Map::new();
    extra.insert("id".into(), Value::String(id.to_string()));
    AutomationPoint {
        step,
        value,
        curve: Some(curve.to_string()),
        extra,
    }
}

/// Sorts, clamps and keeps one point per step (the later one wins).
pub fn normalize(target: &str, points: &[AutomationPoint]) -> Vec<AutomationPoint> {
    let mut out: Vec<AutomationPoint> = Vec::new();
    for p in points {
        if !p.step.is_finite() {
            continue;
        }
        let step = p.step.round().max(0.0);
        let fixed = point(&point_id(p), step, clamp(target, p.value), curve(p));
        match out.iter_mut().find(|q| q.step == step) {
            Some(q) => *q = fixed,
            None => out.push(fixed),
        }
    }
    out.sort_by(|a, b| a.step.total_cmp(&b.step));
    out
}

/// Value at an arrangement step; the first and last values are held outside.
pub fn value_at(points: &[AutomationPoint], step: f64, fallback: f64) -> f64 {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return fallback;
    };
    if step <= first.step {
        return first.value;
    }
    if step >= last.step {
        return last.value;
    }
    for pair in points.windows(2) {
        let (left, right) = (&pair[0], &pair[1]);
        if step > right.step {
            continue;
        }
        let span = right.step - left.step;
        if span <= 0.0 {
            return right.value;
        }
        let t = ((step - left.step) / span).clamp(0.0, 1.0);
        if t >= 1.0 {
            return right.value;
        }
        return match curve(left) {
            "hold" => left.value,
            "smooth" => left.value + (right.value - left.value) * (t * t * (3.0 - 2.0 * t)),
            _ => left.value + (right.value - left.value) * t,
        };
    }
    last.value
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Preset {
    FadeIn,
    Tremolo,
    Ducking,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::FadeIn, Preset::Tremolo, Preset::Ducking];

    fn key(self) -> &'static str {
        match self {
            Preset::FadeIn => "fade-in",
            Preset::Tremolo => "tremolo",
            Preset::Ducking => "ducking",
        }
    }

    /// Fade-in and ducking are volume gestures; pan has no defined target.
    pub fn applies_to(self, target: &str) -> bool {
        self == Preset::Tremolo || target != "pan"
    }
}

/// Grid-aligned, tempo-synced points for `preset` over `length` steps.
pub fn preset(target: &str, preset: Preset, length: u32, bar_steps: u32) -> Vec<AutomationPoint> {
    let length = length.max(1) as i64;
    let bar_steps = bar_steps.max(1) as i64;
    let mut points: Vec<AutomationPoint> = Vec::new();
    let mut add = |step: i64, value: f64, c: &str| {
        let step = step.clamp(0, length);
        if points.iter().any(|p| p.step == step as f64) {
            return;
        }
        let id = format!("ap_{}_{step}", preset.key());
        points.push(point(&id, step as f64, clamp(target, value), c));
    };
    if !preset.applies_to(target) {
        return Vec::new();
    }
    match preset {
        Preset::FadeIn => {
            add(0, 0.0, "smooth");
            add(length.min(bar_steps * 4), 1.0, "linear");
        }
        Preset::Tremolo => {
            let (high, low) = if target == "pan" {
                (0.8, -0.8)
            } else {
                (1.0, 0.2)
            };
            let mut step = 0;
            let mut last = high;
            while step <= length {
                last = if step % 4 == 0 { high } else { low };
                add(step, last, "smooth");
                step += 2;
            }
            add(length, last, "linear");
        }
        Preset::Ducking => {
            let mut beat = 0;
            while beat <= length {
                add(beat, 1.0, "smooth");
                add(beat + 1, 0.3, "smooth");
                add(beat + 3, 1.0, "smooth");
                beat += 4;
            }
            add(length, 1.0, "linear");
        }
    }
    points
}

impl Project {
    /// Points of a strip's lane, empty when it has none.
    pub fn lane_points(&self, strip: u32, target: &str) -> Vec<AutomationPoint> {
        self.strips
            .iter()
            .find(|s| s.id == strip)
            .and_then(|s| s.automation.iter().find(|l| l.target == target))
            .map(|l| l.points.clone())
            .unwrap_or_default()
    }

    /// Replaces a lane's points (normalized); keeps one lane per target.
    pub fn set_lane(&mut self, strip: u32, target: &str, points: &[AutomationPoint]) {
        let Some(s) = self.strips.iter_mut().find(|s| s.id == strip) else {
            return;
        };
        let points = normalize(target, points);
        match s.automation.iter_mut().find(|l| l.target == target) {
            Some(lane) => lane.points = points,
            None => s.automation.push(AutomationLane {
                target: target.to_string(),
                points,
                extra: Map::new(),
            }),
        }
    }

    /// Length of the automation lane: the song, at least one bar of 16ths.
    pub fn automation_length(&self) -> u32 {
        crate::playback::song_steps(self).max(16)
    }
}
