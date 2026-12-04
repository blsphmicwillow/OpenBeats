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
    /// `follow[track][scene]`: what the slot does after a while (None = loop).
    pub follow: Vec<Vec<Option<Follow>>>,
}

/// What a track does when a slot's follow action fires. `Next` and
/// `Previous` wrap around the column's filled slots, `Other` picks a random
/// filled slot that is not this one, `Again` restarts this slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowKind {
    Next,
    Previous,
    First,
    Random,
    Other,
    Again,
    Stop,
}

impl FollowKind {
    pub const ALL: [FollowKind; 7] = [
        FollowKind::Next,
        FollowKind::Previous,
        FollowKind::First,
        FollowKind::Random,
        FollowKind::Other,
        FollowKind::Again,
        FollowKind::Stop,
    ];

    pub fn key(self) -> &'static str {
        match self {
            FollowKind::Next => "next",
            FollowKind::Previous => "previous",
            FollowKind::First => "first",
            FollowKind::Random => "random",
            FollowKind::Other => "other",
            FollowKind::Again => "again",
            FollowKind::Stop => "stop",
        }
    }

    /// The web app's menu label (a dictionary key).
    pub fn label(self) -> &'static str {
        match self {
            FollowKind::Next => "Next",
            FollowKind::Previous => "Previous",
            FollowKind::First => "First",
            FollowKind::Random => "Random",
            FollowKind::Other => "Any other",
            FollowKind::Again => "Play again",
            FollowKind::Stop => "Stop",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            FollowKind::Next => "↓",
            FollowKind::Previous => "↑",
            FollowKind::First => "⤒",
            FollowKind::Random => "⚄",
            FollowKind::Other => "⇄",
            FollowKind::Again => "↻",
            FollowKind::Stop => "■",
        }
    }
}

pub const FOLLOW_BARS: [u32; 5] = [1, 2, 4, 8, 16];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Follow {
    pub action: FollowKind,
    pub bars: u32,
}

/// `normalizeFollow`.
pub fn read_follow(raw: &Value) -> Option<Follow> {
    let key = raw.get("action")?.as_str()?;
    let action = FollowKind::ALL.into_iter().find(|k| k.key() == key)?;
    let bars = raw["bars"]
        .as_f64()
        .filter(|b| b.is_finite())
        .map_or(4, |b| (b.round() as i64).clamp(1, 64) as u32);
    Some(Follow { action, bars })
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
    let follow = (0..project.tracks.len())
        .map(|t| {
            (0..scenes)
                .map(|s| read_follow(&raw["follow"][t][s]))
                .collect()
        })
        .collect();
    Grid {
        scenes,
        slots,
        quantize,
        follow,
    }
}

pub fn store(project: &mut Project, g: &Grid) {
    let follow: Vec<Vec<Value>> = g
        .follow
        .iter()
        .map(|col| {
            col.iter()
                .map(|f| {
                    f.map_or(
                        Value::Null,
                        |f| json!({"action": f.action.key(), "bars": f.bars}),
                    )
                })
                .collect()
        })
        .collect();
    project.extra.insert(
        "session".into(),
        json!({"scenes": g.scenes, "slots": g.slots, "quantize": g.quantize, "follow": follow}),
    );
}

/// `setFollow`: sets or clears a slot's follow action.
pub fn set_follow(project: &mut Project, track: usize, scene: usize, follow: Option<Follow>) {
    let mut g = grid(project);
    if let Some(cell) = g.follow.get_mut(track).and_then(|c| c.get_mut(scene)) {
        *cell = follow.map(|f| Follow {
            bars: f.bars.clamp(1, 64),
            ..f
        });
        store(project, &g);
    }
}

/// `followTarget`: the scene a follow action moves to, or None to stop.
/// `random` is in 0..1.
pub fn follow_target(
    g: &Grid,
    track: usize,
    scene: usize,
    action: FollowKind,
    random: f64,
) -> Option<usize> {
    let filled: Vec<usize> = g
        .slots
        .get(track)
        .map(|col| {
            col.iter()
                .enumerate()
                .filter(|(_, p)| p.is_some())
                .map(|(i, _)| i)
                .collect()
        })
        .unwrap_or_default();
    if action == FollowKind::Stop || filled.is_empty() {
        return None;
    }
    let pick = |from: &[usize]| from[((random * from.len() as f64) as usize).min(from.len() - 1)];
    Some(match action {
        FollowKind::Again => scene,
        FollowKind::First => filled[0],
        FollowKind::Next => filled
            .iter()
            .copied()
            .find(|&i| i > scene)
            .unwrap_or(filled[0]),
        FollowKind::Previous => filled
            .iter()
            .rev()
            .copied()
            .find(|&i| i < scene)
            .unwrap_or(filled[filled.len() - 1]),
        FollowKind::Random => pick(&filled),
        FollowKind::Other => {
            let others: Vec<usize> = filled.iter().copied().filter(|&i| i != scene).collect();
            if others.is_empty() {
                scene
            } else {
                pick(&others)
            }
        }
        FollowKind::Stop => return None,
    })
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
        for col in &mut g.follow {
            col.resize(g.scenes, None);
        }
    }
    if pattern.is_none() {
        g.follow[track][scene] = None;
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
        for col in &mut g.follow {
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
    /// Scene it was launched from, so follow actions know where they are.
    pub scene: Option<usize>,
}

/// What plays per track, and what is waiting for the next boundary:
/// `None` nothing queued, `Some(None)` stop, `Some(Some(p))` launch `p`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub active: Vec<Option<Slot>>,
    pub queued: Vec<Option<Option<String>>>,
    /// Per track: the scene of the queued pattern, when known.
    pub queued_scene: Vec<Option<usize>>,
}

impl Live {
    fn fit(&mut self, tracks: usize) {
        if self.active.len() < tracks {
            self.active.resize(tracks, None);
        }
        if self.queued.len() < tracks {
            self.queued.resize(tracks, None);
        }
        if self.queued_scene.len() < tracks {
            self.queued_scene.resize(tracks, None);
        }
    }

    pub fn queue_slot(&mut self, track: usize, pattern: &str, scene: Option<usize>) {
        self.fit(track + 1);
        self.queued[track] = Some(Some(pattern.into()));
        self.queued_scene[track] = scene;
    }

    pub fn queue_stop(&mut self, track: usize) {
        self.fit(track + 1);
        self.queued[track] = Some(None);
    }

    pub fn queue_scene(&mut self, g: &Grid, scene: usize) {
        self.fit(g.slots.len());
        for (t, col) in g.slots.iter().enumerate() {
            self.queued[t] = Some(col.get(scene).cloned().flatten());
            self.queued_scene[t] = Some(scene);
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
        let scenes = std::mem::take(&mut self.queued_scene);
        self.fit(queued.len());
        for (t, q) in queued.into_iter().enumerate() {
            match q {
                None => {}
                Some(None) => self.active[t] = None,
                Some(Some(pattern)) => {
                    self.active[t] = Some(Slot {
                        pattern,
                        start: step,
                        scene: scenes.get(t).copied().flatten(),
                    })
                }
            }
        }
        self.queued = vec![None; self.active.len()];
        self.queued_scene = vec![None; self.active.len()];
        true
    }

    /// `applyFollowActions` over the clock steps in `(from, to]`: a slot
    /// launched at `start` with an action after N bars moves on at
    /// `start + N bars`. A launch queued for the track wins. Returns true
    /// when something changed.
    pub fn follow(
        &mut self,
        g: &Grid,
        from: u64,
        to: u64,
        mut random: impl FnMut() -> f64,
    ) -> bool {
        let mut changed = false;
        for track in 0..self.active.len() {
            if self.queued.get(track).is_some_and(Option::is_some) {
                continue;
            }
            // A short loop can follow more than once inside a long jump.
            for _ in 0..64 {
                let Some(slot) = &self.active[track] else {
                    break;
                };
                let Some(scene) = slot.scene else { break };
                let Some(f) = g
                    .follow
                    .get(track)
                    .and_then(|c| c.get(scene))
                    .copied()
                    .flatten()
                else {
                    break;
                };
                let due = slot.start + (f.bars * STEPS_PER_BAR) as u64;
                if due <= from || due > to {
                    break;
                }
                let target = follow_target(g, track, scene, f.action, random());
                let pattern = target.and_then(|t| g.slots[track].get(t).cloned().flatten());
                self.active[track] = match (pattern, target) {
                    (Some(pattern), Some(scene)) => Some(Slot {
                        pattern,
                        start: due,
                        scene: Some(scene),
                    }),
                    _ => None,
                };
                changed = true;
            }
        }
        changed
    }
}

/// One stretch of a captured performance: a pattern that played on a track
/// from `start` until `end` (exclusive; None while it still plays).
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub track: usize,
    pub pattern: String,
    pub start: u64,
    pub end: Option<u64>,
}

/// `captureChanges`: records what changed between two live states at `step`.
pub fn capture_changes(spans: &mut Vec<Span>, before: &Live, after: &Live, step: u64) {
    capture_each(spans, before, after, |_| step);
}

/// Like `capture_changes`, but a track that started a slot records it at the
/// slot's own start (follow actions land between launch boundaries); a track
/// that stopped records `stop_at`.
pub fn capture_at_starts(spans: &mut Vec<Span>, before: &Live, after: &Live, stop_at: u64) {
    capture_each(spans, before, after, |b| b.map_or(stop_at, |s| s.start));
}

fn capture_each(
    spans: &mut Vec<Span>,
    before: &Live,
    after: &Live,
    at: impl Fn(Option<&Slot>) -> u64,
) {
    let tracks = before.active.len().max(after.active.len());
    for track in 0..tracks {
        let a = before.active.get(track).cloned().flatten();
        let b = after.active.get(track).cloned().flatten();
        let same = match (&a, &b) {
            (None, None) => true,
            (Some(a), Some(b)) => a.pattern == b.pattern && a.start == b.start,
            _ => false,
        };
        if same {
            continue;
        }
        let step = at(b.as_ref());
        for span in spans.iter_mut() {
            if span.track == track && span.end.is_none() {
                span.end = Some(step);
            }
        }
        if let Some(b) = b {
            spans.push(Span {
                track,
                pattern: b.pattern,
                start: step,
                end: None,
            });
        }
    }
}

/// `closeCapture`: ends every open span at `step`, dropping empty ones.
pub fn close_capture(spans: &[Span], step: u64) -> Vec<Span> {
    spans
        .iter()
        .map(|s| Span {
            end: Some(s.end.unwrap_or(step)),
            ..s.clone()
        })
        .filter(|s| s.end.unwrap_or(0) > s.start)
        .collect()
}

/// `captureToClips`: (track, pattern, start, len) clips placed from song
/// step `at`, keeping their timing; the first captured bar lands on `at`.
pub fn capture_to_clips(
    spans: &[Span],
    at: u64,
    steps_per_bar: u64,
) -> Vec<(usize, String, u64, u64)> {
    let closed: Vec<&Span> = spans
        .iter()
        .filter(|s| s.end.is_some_and(|e| e > s.start))
        .collect();
    let Some(first) = closed.iter().map(|s| s.start).min() else {
        return Vec::new();
    };
    let origin = first - first % steps_per_bar.max(1);
    let mut out: Vec<_> = closed
        .iter()
        .map(|s| {
            (
                s.track,
                s.pattern.clone(),
                at + s.start - origin,
                s.end.unwrap_or(s.start) - s.start,
            )
        })
        .collect();
    out.sort_by_key(|c| (c.2, c.0));
    out
}

/// Writes a captured take after everything already in the Playlist (rounded
/// up to a bar). Returns the number of clips and the 1-based bar they start.
pub fn commit_capture(project: &mut Project, spans: &[Span], end: u64) -> Option<(usize, u64)> {
    let spans = close_capture(spans, end);
    let spb = STEPS_PER_BAR as u64;
    let pattern_end = project
        .clips
        .iter()
        .map(|c| c.start + c.len)
        .fold(0.0, f64::max);
    let audio_end = project
        .audio_clips
        .iter()
        .map(|c| {
            (c["start_tick"].as_f64().unwrap_or(0.0) + c["length_ticks"].as_f64().unwrap_or(0.0))
                / crate::media::TICKS_PER_STEP
        })
        .fold(0.0, f64::max);
    let at = (pattern_end.max(audio_end) / spb as f64).ceil() as u64 * spb;
    let tracks = project.tracks.len();
    let clips: Vec<_> = capture_to_clips(&spans, at, spb)
        .into_iter()
        .filter(|c| c.0 < tracks)
        .collect();
    if clips.is_empty() {
        return None;
    }
    let n = clips.len();
    for (track, pattern, start, len) in clips {
        let clip = json!({"id": crate::model::uid("cl"), "pattern": pattern, "track": track,
            "start": start, "len": len});
        if let Ok(clip) = serde_json::from_value(clip) {
            project.clips.push(clip);
        }
    }
    Some((n, at / spb + 1))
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
        // Each pass of the pattern starts on a loop position b with
        // (b - start) % plen == 0. Its loop number is counted from the
        // session step that position stands for in the current cycle, and
        // step logic resolves per pass with the web app's `s{track}` key.
        let key = format!("s{track}");
        let base = clock - clock % len as u64;
        let first = (slot.start % plen) as i64 - plen as i64;
        let mut begin = first;
        while begin < len as i64 {
            let mut at_clock = base as i64 + begin;
            if at_clock < slot.start as i64 {
                at_clock += len as i64;
            }
            let iteration = (at_clock - slot.start as i64).div_euclid(plen as i64);
            for (channel, n) in crate::playback::resolved_pattern(project, pattern, iteration, &key)
            {
                let at = begin as f64 + n.start;
                if at >= 0.0 && at < len as f64 {
                    notes.push(
                        json!({"channel": channel, "pitch": n.pitch.round().clamp(0.0, 127.0) as u8,
                        "start": at, "len": n.len, "vel": n.vel, "gain": 1, "pan": 0}),
                    );
                }
            }
            begin += plen as i64;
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
