//! Step logic: per-note chance, ratchets and trig conditions
//! (`src/model/stepLogic.ts`). Whether a chance step plays on a loop is a
//! hash of (project seed, key, note id, loop), the same as the web app, so
//! every path hears the same take. Change the seed to re-roll.

use crate::model::{Note, Pattern, Project};
use serde_json::{json, Value};

pub const RATCHET_MAX: u32 = 8;
pub const CHANCE_PRESETS: [f64; 5] = [1.0, 0.75, 0.5, 0.25, 0.1];
pub const CONDITION_PRESETS: [(u32, u32); 8] = [
    (1, 2),
    (2, 2),
    (1, 4),
    (2, 4),
    (3, 4),
    (4, 4),
    (1, 8),
    (8, 8),
];

/// 32-bit FNV-1a over UTF-16 code units with a final avalanche, in [0, 1).
pub fn hash01(text: &str) -> f64 {
    let mut h: u32 = 0x811c9dc5;
    for unit in text.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h ^= h >> 16;
    h = h.wrapping_mul(0x85ebca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2ae35);
    h ^= h >> 16;
    h as f64 / 4294967296.0
}

pub fn seed(project: &Project) -> f64 {
    project
        .extra
        .get("seed")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

pub fn chance(n: &Note) -> f64 {
    n.extra
        .get("chance")
        .and_then(Value::as_f64)
        .filter(|c| c.is_finite())
        .map_or(1.0, |c| c.clamp(0.0, 1.0))
}

pub fn ratchet(n: &Note) -> u32 {
    n.extra
        .get("ratchet")
        .and_then(Value::as_f64)
        .filter(|r| r.is_finite())
        .map_or(1, |r| {
            (r.round() as i64).clamp(1, RATCHET_MAX as i64) as u32
        })
}

pub fn condition(n: &Note) -> Option<(u32, u32)> {
    let c = n.extra.get("cond")?;
    let of = c.get("of")?.as_f64()?.round();
    let k = c.get("n")?.as_f64()?.round();
    if !of.is_finite() || !k.is_finite() || of < 2.0 {
        return None;
    }
    Some((k.clamp(1.0, of) as u32, of.min(16.0) as u32))
}

pub fn has_step_logic(n: &Note) -> bool {
    chance(n) < 1.0 || ratchet(n) > 1 || condition(n).is_some()
}

pub fn pattern_has_step_logic(p: &Pattern) -> bool {
    p.notes.values().flatten().any(has_step_logic)
}

/// JS `String(number)` for the hash key: integers print without a fraction.
fn js_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e21 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// Does `note` play on loop `iteration`? `key` tells copies of a pattern
/// apart (a clip id, `s{track}` in the Session view, or "" for the pattern).
pub fn note_plays(n: &Note, iteration: i64, seed: f64, key: &str) -> bool {
    if let Some((k, of)) = condition(n) {
        if iteration.rem_euclid(of as i64) + 1 != k as i64 {
            return false;
        }
    }
    let c = chance(n);
    if c >= 1.0 {
        return true;
    }
    if c <= 0.0 {
        return false;
    }
    hash01(&format!("{}|{key}|{}|{iteration}", js_num(seed), n.id)) < c
}

/// The notes that sound on one loop: conditions and chance filter, ratchets
/// split a note into equal retriggers inside its length.
pub fn resolve_notes(notes: &[Note], iteration: i64, seed: f64, key: &str) -> Vec<Note> {
    if !notes.iter().any(has_step_logic) {
        return notes.to_vec();
    }
    let mut out = Vec::new();
    for n in notes {
        if !note_plays(n, iteration, seed, key) {
            continue;
        }
        let r = ratchet(n);
        if r == 1 {
            out.push(n.clone());
            continue;
        }
        let len = n.len / r as f64;
        for k in 0..r {
            let mut part = n.clone();
            part.id = format!("{}~{k}", n.id);
            part.start = n.start + k as f64 * len;
            part.len = len;
            part.extra.insert("ratchet".into(), json!(1));
            out.push(part);
        }
    }
    out
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Loops the native engine needs unrolled to sound as it does live: the LCM
/// of the condition cycles, at least 8 with chance in play, at most 64.
pub fn unroll_loops(p: Option<&Pattern>) -> u32 {
    let mut loops = 1u32;
    for n in p.into_iter().flat_map(|p| p.notes.values().flatten()) {
        if let Some((_, of)) = condition(n) {
            loops = loops / gcd(loops, of) * of;
        }
        if chance(n) < 1.0 {
            loops = loops / gcd(loops, 8) * 8;
        }
        loops = loops.min(64 * 8);
    }
    loops.min(64)
}

/// Short badge text for a step: "50%", "×3", "1:4", joined.
pub fn label(n: &Note) -> String {
    let mut parts = Vec::new();
    let c = chance(n);
    if c < 1.0 {
        parts.push(format!("{}%", (c * 100.0).round()));
    }
    let r = ratchet(n);
    if r > 1 {
        parts.push(format!("×{r}"));
    }
    if let Some((k, of)) = condition(n) {
        parts.push(format!("{k}:{of}"));
    }
    parts.join(" ")
}

/// A change to one step's logic (`setStepLogic`). `None` leaves a field;
/// chance 1, ratchet 1 and `Some(None)` for the condition clear them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepPatch {
    pub chance: Option<f64>,
    pub ratchet: Option<u32>,
    pub cond: Option<Option<(u32, u32)>>,
}

impl StepPatch {
    pub const RESET: StepPatch = StepPatch {
        chance: Some(1.0),
        ratchet: Some(1),
        cond: Some(None),
    };
}

impl Project {
    /// The current pattern's note on `step` of a channel, if any.
    pub fn step_note(&self, channel: &str, step: u32) -> Option<&Note> {
        self.current_pattern()?
            .notes
            .get(channel)?
            .iter()
            .find(|n| (n.start - step as f64).abs() < 0.01)
    }

    pub fn set_step_logic(&mut self, channel: &str, step: u32, patch: StepPatch) {
        let Some(notes) = self
            .current_pattern_mut()
            .and_then(|p| p.notes.get_mut(channel))
        else {
            return;
        };
        for n in notes
            .iter_mut()
            .filter(|n| (n.start - step as f64).abs() < 0.01)
        {
            if let Some(c) = patch.chance {
                let c = c.clamp(0.0, 1.0);
                if c >= 1.0 {
                    n.extra.remove("chance");
                } else {
                    n.extra.insert("chance".into(), json!(c));
                }
            }
            if let Some(r) = patch.ratchet {
                let r = r.clamp(1, RATCHET_MAX);
                if r <= 1 {
                    n.extra.remove("ratchet");
                } else {
                    n.extra.insert("ratchet".into(), json!(r));
                }
            }
            match patch.cond {
                None => {}
                Some(Some((k, of))) if of >= 2 => {
                    n.extra
                        .insert("cond".into(), json!({"n": k.clamp(1, of), "of": of}));
                }
                Some(_) => {
                    n.extra.remove("cond");
                }
            }
        }
    }

    /// A new seed: every chance step rolls again (`rerollChance`).
    pub fn reroll_chance(&mut self, seed: u32) {
        self.extra
            .insert("seed".into(), json!(seed % 1_000_000 + 1));
    }
}
