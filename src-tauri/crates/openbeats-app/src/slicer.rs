//! Slicing audio clips at transients or on a grid. Mirrors
//! `src/model/slicer.ts` and `clipSplit.ts`.

use crate::model::{uid, Project};
use serde_json::Value;

const HOP: usize = 256;
const FRAME: usize = 512;
const SILENCE_DB: f64 = -60.0;
pub const TICKS_PER_STEP: f64 = 120.0;

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Onset times in seconds. Sensitivity 0..1: higher finds softer hits.
pub fn detect_transients(samples: &[f32], sr: f32, sensitivity: f64, min_gap_sec: f64) -> Vec<f64> {
    let sensitivity = sensitivity.clamp(0.0, 1.0);
    let min_gap = min_gap_sec.max(0.0);
    if samples.len() < FRAME {
        return Vec::new();
    }
    let frames = (samples.len() - FRAME) / HOP + 1;
    let level: Vec<f64> = (0..frames)
        .map(|f| {
            let sum: f64 = samples[f * HOP..f * HOP + FRAME]
                .iter()
                .map(|s| (*s as f64).powi(2))
                .sum();
            10.0 * (sum / FRAME as f64 + 1e-12).log10()
        })
        .collect();
    let loudest = level.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let rise_db = lerp(18.0, 4.0, sensitivity);
    let floor_db = SILENCE_DB.max(loudest - lerp(24.0, 70.0, sensitivity));
    let mut rise = vec![0.0; frames];
    for f in 1..frames {
        let before = level[f - 1]
            .min(level[f.saturating_sub(2)])
            .min(level[f.saturating_sub(3)]);
        rise[f] = if level[f] >= floor_db {
            level[f] - before
        } else {
            0.0
        };
    }
    let mut out: Vec<f64> = Vec::new();
    let mut f = 1;
    while f < frames {
        if rise[f] < rise_db {
            f += 1;
            continue;
        }
        let mut best = f;
        while f < frames && rise[f] >= rise_db {
            if rise[f] > rise[best] {
                best = f;
            }
            f += 1;
        }
        let from = (best - 1) * HOP;
        let to = samples.len().min(best * HOP + FRAME);
        let peak = samples[from..to].iter().fold(0f32, |p, s| p.max(s.abs()));
        let mut at = from;
        while at < to && samples[at].abs() < peak * 0.25 {
            at += 1;
        }
        let time = at as f64 / sr as f64;
        if out.last().is_none_or(|last| time - last >= min_gap) {
            out.push(time);
        }
    }
    out
}

fn num(c: &Value, k: &str) -> f64 {
    c[k].as_f64().unwrap_or(0.0)
}

/// Timeline ticks for onsets inside the clip's window.
pub fn transient_slice_ticks(clip: &Value, onsets: &[f64], bpm: f64) -> Vec<f64> {
    let offset = num(clip, "source_offset_ticks").max(0.0);
    let (start, end) = (
        num(clip, "start_tick"),
        num(clip, "start_tick") + num(clip, "length_ticks"),
    );
    let mut ticks: Vec<f64> = onsets
        .iter()
        .map(|sec| start + (sec * bpm * 480.0 / 60.0).round() - offset)
        .filter(|t| *t > start && *t < end)
        .collect();
    ticks.sort_by(f64::total_cmp);
    ticks.dedup();
    ticks
}

pub fn grid_slice_ticks(clip: &Value, every_steps: f64) -> Vec<f64> {
    let every = (every_steps * TICKS_PER_STEP).round().max(1.0);
    let (start, end) = (
        num(clip, "start_tick"),
        num(clip, "start_tick") + num(clip, "length_ticks"),
    );
    let mut out = Vec::new();
    let mut t = start + every;
    while t < end {
        out.push(t);
        t += every;
    }
    out
}

/// Splits a clip at a timeline tick into two contiguous clips.
pub fn split(clip: &Value, at_tick: f64) -> Option<(Value, Value)> {
    let at = at_tick.round();
    let start = num(clip, "start_tick");
    let end = start + num(clip, "length_ticks");
    if at <= start || at >= end {
        return None;
    }
    let (left_len, right_len) = (at - start, end - at);
    let offset = num(clip, "source_offset_ticks").max(0.0);
    let mut l = clip.clone();
    let mut r = clip.clone();
    l["id"] = uid("ac").into();
    l["length_ticks"] = left_len.into();
    l["source_offset_ticks"] = offset.into();
    l["fade_in"] = num(clip, "fade_in").min(left_len).into();
    l["fade_out"] = 0.0.into();
    r["id"] = uid("ac").into();
    r["start_tick"] = at.into();
    r["length_ticks"] = right_len.into();
    r["source_offset_ticks"] = (offset + left_len).into();
    r["fade_in"] = 0.0.into();
    r["fade_out"] = num(clip, "fade_out").min(right_len).into();
    Some((l, r))
}

impl Project {
    /// Cuts an audio clip into contiguous clips at the ticks, optionally
    /// snapping each start to a grid. Returns the new ids.
    pub fn slice_audio_clip(
        &mut self,
        id: &str,
        ticks: &[f64],
        snap_steps: Option<f64>,
    ) -> Vec<String> {
        let Some(index) = self.audio_clips.iter().position(|c| c["id"] == id) else {
            return Vec::new();
        };
        let mut cuts: Vec<f64> = ticks.iter().map(|t| t.round()).collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let mut parts = Vec::new();
        let mut rest = self.audio_clips[index].clone();
        for t in cuts {
            if let Some((l, r)) = split(&rest, t) {
                parts.push(l);
                rest = r;
            }
        }
        if parts.is_empty() {
            return Vec::new();
        }
        parts.push(rest);
        if let Some(grid) = snap_steps {
            let g = (grid * TICKS_PER_STEP).round().max(1.0);
            for p in &mut parts {
                p["start_tick"] = ((num(p, "start_tick") / g).round() * g).max(0.0).into();
            }
        }
        let ids = parts
            .iter()
            .filter_map(|p| p["id"].as_str().map(String::from))
            .collect();
        self.audio_clips.splice(index..=index, parts);
        ids
    }
}
