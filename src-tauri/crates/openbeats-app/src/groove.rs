//! Groove extraction and groove quantize (`src/model/groove.ts`). A groove is
//! the lean and accent of each 16th in one or two bars, taken from played
//! notes or from the hits in an audio clip. Applying it moves notes to the
//! nearest step plus that step's lean and scales velocity by its accent.

use crate::model::{uid, Note, Project};
use crate::note_tools::Ids;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MAX_OFFSET: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GrooveSlot {
    pub offset: f64,
    pub vel: f64,
}

const FLAT: GrooveSlot = GrooveSlot {
    offset: 0.0,
    vel: 1.0,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Groove {
    pub id: String,
    pub name: String,
    pub slots: Vec<GrooveSlot>,
}

impl Groove {
    pub fn is_preset(&self) -> bool {
        self.id.starts_with("preset:")
    }
}

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn swing(amount: f64) -> Vec<GrooveSlot> {
    (0..16)
        .map(|i| GrooveSlot {
            offset: if i % 2 == 1 { amount } else { 0.0 },
            vel: if i % 4 == 0 {
                1.0
            } else if i % 2 == 1 {
                0.8
            } else {
                0.92
            },
        })
        .collect()
}

fn lean(amount: f64) -> Vec<GrooveSlot> {
    (0..16)
        .map(|i| GrooveSlot {
            offset: if i % 4 == 0 { amount / 2.0 } else { amount },
            vel: if i % 4 == 0 { 1.0 } else { 0.88 },
        })
        .collect()
}

/// Built-in grooves that need no source material.
pub fn presets() -> Vec<Groove> {
    let g = |id: &str, name: &str, slots| Groove {
        id: format!("preset:{id}"),
        name: name.into(),
        slots,
    };
    vec![
        g("swing-light", "Swing 16 (light)", swing(0.12)),
        g("swing-heavy", "Swing 16 (heavy)", swing(0.28)),
        g("laid-back", "Laid back", lean(0.08)),
        g("pushed", "Pushed", lean(-0.06)),
    ]
}

/// Averages where each 16th was hit. Unhit slots stay straight; a source of
/// two bars or more gives 32 slots.
pub fn extract(hits: &[(f64, f64)], name: &str, length: Option<usize>) -> Option<Groove> {
    if hits.len() < 2 {
        return None;
    }
    let end = hits.iter().map(|h| h.0).fold(f64::MIN, f64::max);
    let size = length.unwrap_or(if end >= 24.0 { 32 } else { 16 }) as i64;
    let mut sums = vec![(0.0, 0.0, 0u32); size as usize];
    for &(step, vel) in hits {
        let grid = step.round();
        let slot = (grid as i64).rem_euclid(size) as usize;
        sums[slot].0 += (step - grid).clamp(-MAX_OFFSET, MAX_OFFSET);
        sums[slot].1 += vel.clamp(0.0, 1.0);
        sums[slot].2 += 1;
    }
    let used: Vec<_> = sums.iter().filter(|s| s.2 > 0).collect();
    let mean = used.iter().map(|s| s.1 / s.2 as f64).sum::<f64>() / used.len() as f64;
    let mean = if mean > 0.0 { mean } else { 1.0 };
    let slots = sums
        .iter()
        .map(|&(o, v, c)| {
            if c == 0 {
                FLAT
            } else {
                GrooveSlot {
                    offset: round(o / c as f64),
                    vel: round((v / c as f64 / mean).clamp(0.1, 1.5)),
                }
            }
        })
        .collect();
    Some(Groove {
        id: uid("gr"),
        name: name.into(),
        slots,
    })
}

pub fn from_notes(notes: &[&Note], name: &str) -> Option<Groove> {
    let first = notes.iter().map(|n| n.start).fold(f64::INFINITY, f64::min);
    if !first.is_finite() {
        return None;
    }
    let from = (first / 16.0).floor() * 16.0;
    let hits: Vec<(f64, f64)> = notes.iter().map(|n| (n.start - from, n.vel)).collect();
    extract(&hits, name, None)
}

/// Onsets as (seconds from the clip start, peak level), at `bpm`.
pub fn from_onsets(onsets: &[(f64, f64)], bpm: f64, name: &str) -> Option<Groove> {
    let step_sec = 60.0 / bpm.max(1.0) / 4.0;
    let loudest = onsets.iter().map(|o| o.1).fold(1e-9, f64::max);
    let hits: Vec<(f64, f64)> = onsets
        .iter()
        .map(|&(t, l)| (t / step_sec, l / loudest))
        .collect();
    extract(&hits, name, None)
}

/// Groove quantize: the chosen notes move `amount` (0..1) of the way to their
/// nearest step plus the groove's lean, with velocity scaled the same way.
pub fn apply(notes: &[Note], ids: &Ids, groove: &Groove, amount: f64) -> Vec<Note> {
    let k = amount.clamp(0.0, 1.0);
    let size = groove.slots.len().max(1) as i64;
    notes
        .iter()
        .map(|n| {
            let mut n = n.clone();
            if ids.contains(&n.id) {
                let grid = n.start.round();
                let slot = groove
                    .slots
                    .get((grid as i64).rem_euclid(size) as usize)
                    .copied()
                    .unwrap_or(FLAT);
                let target = (grid + slot.offset).max(0.0);
                n.start = round(n.start + (target - n.start) * k);
                n.vel = (n.vel * (1.0 + (slot.vel - 1.0) * k)).clamp(0.05, 1.0);
            }
            n
        })
        .collect()
}

/// Takes a groove from the hits in a Playlist audio clip's visible window.
/// Errors are web dictionary keys, ready to translate.
pub fn from_clip(project: &Project, clip_id: &str) -> Result<Groove, &'static str> {
    let clip = project
        .audio_clips
        .iter()
        .find(|c| c["id"] == clip_id)
        .ok_or("That clip’s audio is not loaded yet.")?;
    let ratio = clip["stretch_ratio"].as_f64().unwrap_or(1.0);
    if clip["reversed"].as_bool().unwrap_or(false) || (ratio - 1.0).abs() > 1e-9 {
        return Err("Groove extraction needs an unstretched, forward clip.");
    }
    let audio = crate::clip_dsp::clip_audio(project, clip_id)
        .map_err(|_| "That clip’s audio is not loaded yet.")?;
    let sr = audio.sample_rate as f64;
    let secs = |ticks: f64| ticks / crate::media::TICKS_PER_BEAT * 60.0 / project.bpm.max(1.0);
    let from = (secs(clip["source_offset_ticks"].as_f64().unwrap_or(0.0)) * sr).floor() as usize;
    let len = (secs(clip["length_ticks"].as_f64().unwrap_or(0.0)) * sr).ceil() as usize;
    let to = audio.frames().min(from + len);
    let n = audio.channels.len().max(1) as f32;
    let mono: Vec<f32> = (from.min(to)..to)
        .map(|i| audio.channels.iter().map(|c| c[i]).sum::<f32>() / n)
        .collect();
    let window = (sr * 0.02).round() as usize;
    let onsets: Vec<(f64, f64)> = crate::slicer::detect_transients(&mono, sr as f32, 0.5, 0.05)
        .into_iter()
        .map(|t| {
            let at = (t * sr) as usize;
            let level = mono
                .iter()
                .skip(at)
                .take(window)
                .fold(0.0f32, |m, v| m.max(v.abs()));
            (t, level as f64)
        })
        .collect();
    let name = match clip["name"].as_str() {
        Some(n) if !n.is_empty() => format!("{n} groove"),
        _ => "Audio groove".into(),
    };
    from_onsets(&onsets, project.bpm, &name)
        .ok_or("Not enough hits in that clip to take a groove from.")
}

impl Project {
    /// The project's own grooves (`normalizeGrooves` drops malformed ones).
    pub fn grooves(&self) -> Vec<Groove> {
        let Some(Value::Array(raw)) = self.extra.get("grooves") else {
            return Vec::new();
        };
        raw.iter()
            .filter_map(|g| {
                let id = g["id"].as_str()?;
                let slots = g["slots"].as_array()?;
                if slots.len() != 16 && slots.len() != 32 {
                    return None;
                }
                Some(Groove {
                    id: id.into(),
                    name: g["name"].as_str().unwrap_or("Groove").into(),
                    slots: slots
                        .iter()
                        .map(|s| GrooveSlot {
                            offset: s["offset"]
                                .as_f64()
                                .unwrap_or(0.0)
                                .clamp(-MAX_OFFSET, MAX_OFFSET),
                            vel: s["vel"]
                                .as_f64()
                                .filter(|v| *v != 0.0)
                                .unwrap_or(1.0)
                                .clamp(0.1, 1.5),
                        })
                        .collect(),
                })
            })
            .collect()
    }

    fn set_grooves(&mut self, all: Vec<Groove>) {
        if all.is_empty() {
            self.extra.remove("grooves");
        } else {
            self.extra.insert(
                "grooves".into(),
                serde_json::to_value(all).unwrap_or_default(),
            );
        }
    }

    pub fn save_groove(&mut self, groove: Groove) {
        let mut all = self.grooves();
        all.retain(|g| g.id != groove.id);
        all.push(groove);
        self.set_grooves(all);
    }

    pub fn remove_groove(&mut self, id: &str) {
        let mut all = self.grooves();
        all.retain(|g| g.id != id);
        self.set_grooves(all);
    }

    /// Groove-quantizes every note of the current pattern, all channels.
    pub fn apply_groove_to_pattern(&mut self, groove: &Groove, amount: f64) {
        if let Some(p) = self.current_pattern_mut() {
            for notes in p.notes.values_mut() {
                let ids: Ids = notes.iter().map(|n| n.id.clone()).collect();
                *notes = apply(notes, &ids, groove, amount);
            }
        }
    }
}
