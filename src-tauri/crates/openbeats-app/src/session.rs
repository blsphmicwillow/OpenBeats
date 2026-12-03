//! Session view (clip launcher), ported from `src/model/session.ts`.
//!
//! The grid lives in the project (`session`: scenes × tracks of pattern ids,
//! plus the launch quantize). What plays is runtime state (`Live`). The web
//! app drives this through Web Audio; here the native engine plays a looping
//! snapshot built from the active slots, rebuilt whenever a launch lands.

use crate::model::{Project, STEPS_PER_BAR};
use crate::playback::pattern_snapshot_json;
use serde_json::{json, Value};

pub const DEFAULT_SCENES: usize = 4;
pub const MAX_SCENES: usize = 64;
pub const LAUNCH_QUANTIZE: [u32; 3] = [1, 4, 16];
/// Longest loop the session snapshot spans (64 bars).
const MAX_LOOP: u32 = STEPS_PER_BAR * 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub scenes: usize,
    /// `slots[track][scene]`: a pattern id or empty.
    pub slots: Vec<Vec<Option<String>>>,
    pub quantize: u32,
}

/// `normalizeSession`: reads the project's grid, sized to its tracks.
pub fn grid(project: &Project) -> Grid {
    let raw = project.extra.get("session").cloned().unwrap_or(Value::Null);
    let scenes = raw["scenes"]
        .as_u64()
        .map_or(DEFAULT_SCENES, |s| s as usize)
        .clamp(1, MAX_SCENES);
    let slots = (0..project.tracks.len())
        .map(|t| {
            (0..scenes)
                .map(|s| raw["slots"][t][s].as_str().map(String::from))
                .collect()
        })
        .collect();
    let q = raw["quantize"].as_u64().unwrap_or(16) as u32;
    let quantize = if LAUNCH_QUANTIZE.contains(&q) { q } else { 16 };
    Grid {
        scenes,
        slots,
        quantize,
    }
}

pub fn store(project: &mut Project, g: &Grid) {
    project.extra.insert(
        "session".into(),
        json!({"scenes": g.scenes, "slots": g.slots, "quantize": g.quantize}),
    );
}

/// `setSlot`: grows scenes to fit (up to 64); tracks are the project's.
pub fn set_slot(project: &mut Project, track: usize, scene: usize, pattern: Option<String>) {
    let mut g = grid(project);
    if track >= g.slots.len() || scene >= MAX_SCENES {
        return;
    }
    if scene >= g.scenes {
        g.scenes = scene + 1;
        for col in &mut g.slots {
            col.resize(g.scenes, None);
        }
    }
    g.slots[track][scene] = pattern;
    store(project, &g);
}

pub fn add_scene(project: &mut Project) {
    let mut g = grid(project);
    if g.scenes < MAX_SCENES {
        g.scenes += 1;
        for col in &mut g.slots {
            col.push(None);
        }
        store(project, &g);
    }
}

pub fn set_quantize(project: &mut Project, steps: u32) {
    let mut g = grid(project);
    if LAUNCH_QUANTIZE.contains(&steps) {
        g.quantize = steps;
        store(project, &g);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub pattern: String,
    /// Session clock step it started on.
    pub start: u64,
}

/// What plays per track, and what is waiting for the next boundary:
/// `None` nothing queued, `Some(None)` stop, `Some(Some(p))` launch `p`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub active: Vec<Option<Slot>>,
    pub queued: Vec<Option<Option<String>>>,
}

impl Live {
    fn fit(&mut self, tracks: usize) {
        if self.active.len() < tracks {
            self.active.resize(tracks, None);
        }
        if self.queued.len() < tracks {
            self.queued.resize(tracks, None);
        }
    }

    pub fn queue_slot(&mut self, track: usize, pattern: &str) {
        self.fit(track + 1);
        self.queued[track] = Some(Some(pattern.into()));
    }

    pub fn queue_stop(&mut self, track: usize) {
        self.fit(track + 1);
        self.queued[track] = Some(None);
    }

    pub fn queue_scene(&mut self, g: &Grid, scene: usize) {
        self.fit(g.slots.len());
        for (t, col) in g.slots.iter().enumerate() {
            self.queued[t] = Some(col.get(scene).cloned().flatten());
        }
    }

    pub fn queue_stop_all(&mut self) {
        self.queued = self.active.iter().map(|_| Some(None)).collect();
    }

    pub fn has_queued(&self) -> bool {
        self.queued.iter().any(Option::is_some)
    }

    pub fn is_playing(&self) -> bool {
        self.active.iter().any(Option::is_some)
    }

    /// `advanceSession`: on a quantize boundary, queued launches and stops land.
    /// Returns true when something changed.
    pub fn advance(&mut self, step: u64, quantize: u32) -> bool {
        let q = quantize.max(1) as u64;
        if !step.is_multiple_of(q) || !self.has_queued() {
            return false;
        }
        let queued = std::mem::take(&mut self.queued);
        self.fit(queued.len());
        for (t, q) in queued.into_iter().enumerate() {
            match q {
                None => {}
                Some(None) => self.active[t] = None,
                Some(Some(pattern)) => {
                    self.active[t] = Some(Slot {
                        pattern,
                        start: step,
                    })
                }
            }
        }
        self.queued = vec![None; self.active.len()];
        true
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// The loop length that holds every active slot a whole number of times.
pub fn loop_len(project: &Project, live: &Live) -> u32 {
    let mut len = STEPS_PER_BAR;
    for slot in live.active.iter().flatten() {
        let p = project.pattern_steps(&slot.pattern).max(1);
        let next = len / gcd(len, p) * p;
        len = if next > MAX_LOOP { len.max(p) } else { next };
    }
    len
}

/// The engine request for the session at session clock `clock`: one loop of
/// `loop_len` steps in which every active slot repeats from its start, played
/// from `clock % loop_len`.
pub fn snapshot_json(project: &Project, live: &Live, clock: u64) -> Value {
    let len = loop_len(project, live);
    let mut snap = pattern_snapshot_json(project, 0);
    let mut notes = Vec::new();
    for (track, slot) in live.active.iter().enumerate() {
        let Some(slot) = slot else { continue };
        if project.tracks.get(track).is_some_and(|t| t.mute) {
            continue;
        }
        let Some(pattern) = project.pattern(&slot.pattern) else {
            continue;
        };
        let plen = project.pattern_steps(&slot.pattern).max(1) as u64;
        // A pattern step k sounds whenever (clock - start) % plen == k.
        for channel in &project.channels {
            if !project.channel_audible(&channel.id) {
                continue;
            }
            for n in pattern.notes.get(&channel.id).into_iter().flatten() {
                let k = ((n.start * 4.0).round() / 4.0).round() as u64 % plen;
                let first = (k + slot.start) % plen;
                let mut at = first;
                while at < len as u64 {
                    notes.push(json!({"channel": channel.id, "pitch": n.pitch.round().clamp(0.0, 127.0) as u8,
                        "start": at, "len": n.len, "vel": n.vel, "gain": 1, "pan": 0}));
                    at += plen;
                }
            }
        }
    }
    snap["steps"] = json!(len);
    snap["notes"] = json!(notes);
    snap["loop_enabled"] = json!(true);
    snap["loop_start"] = json!(0);
    snap["loop_end"] = json!(len);
    snap["start_step"] = json!((clock % len as u64) as u32);
    snap
}

pub fn playback(
    project: &Project,
    live: &Live,
    clock: u64,
) -> Result<openbeats_audio::sequencer::PlaybackProject, String> {
    let mut snapshot = openbeats_audio::sequencer::PlaybackProject::from_json(
        &snapshot_json(project, live, clock).to_string(),
    )?;
    crate::playback::attach_samples(project, &mut snapshot.channels);
    Ok(snapshot)
}
