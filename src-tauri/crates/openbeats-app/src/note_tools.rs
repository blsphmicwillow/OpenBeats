//! Piano roll note tools: pure transforms over one channel's notes.
//! Each takes the full list and the ids to act on, and returns the new list.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::model::{uid, Note};

pub type Ids = HashSet<String>;

const MIN_LEN: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpMode {
    Up,
    Down,
    UpDown,
}

/// Scale names and their intervals, as offered by the web piano roll.
pub const SCALES: &[(&str, &[u8])] = &[
    ("Off", &[]),
    ("Minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("Major", &[0, 2, 4, 5, 7, 9, 11]),
    ("Dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("Pentatonic", &[0, 3, 5, 7, 10]),
    ("Harmonic", &[0, 2, 3, 5, 7, 8, 11]),
];

/// A copied note, with its start relative to the earliest copied note.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteShape {
    pub pitch: f64,
    pub start: f64,
    pub len: f64,
    pub vel: f64,
}

fn clamp_pitch(p: f64) -> f64 {
    p.clamp(0.0, 127.0)
}

fn clamp_vel(v: f64) -> f64 {
    v.clamp(0.05, 1.0)
}

fn map_selected(notes: &[Note], ids: &Ids, mut f: impl FnMut(&mut Note)) -> Vec<Note> {
    notes
        .iter()
        .map(|n| {
            let mut n = n.clone();
            if ids.contains(&n.id) {
                f(&mut n);
            }
            n
        })
        .collect()
}

fn split(notes: &[Note], ids: &Ids) -> (Vec<Note>, Vec<Note>) {
    notes.iter().cloned().partition(|n| ids.contains(&n.id))
}

fn span(notes: &[&Note]) -> (f64, f64) {
    let from = notes.iter().map(|n| n.start).fold(f64::INFINITY, f64::min);
    let to = notes
        .iter()
        .map(|n| n.start + n.len)
        .fold(f64::NEG_INFINITY, f64::max);
    (from, to)
}

/// Notes grouped by start time (to the millistep), each group low to high.
fn chords(notes: &[Note]) -> Vec<Vec<Note>> {
    let mut groups: BTreeMap<i64, Vec<Note>> = BTreeMap::new();
    for n in notes {
        groups
            .entry((n.start * 1000.0).round() as i64)
            .or_default()
            .push(n.clone());
    }
    groups
        .into_values()
        .map(|mut g| {
            g.sort_by(|a, b| a.pitch.total_cmp(&b.pitch));
            g
        })
        .collect()
}

fn fresh(n: &Note, start: f64, len: f64) -> Note {
    Note {
        id: uid("n"),
        start,
        len,
        ..n.clone()
    }
}

pub fn quantize(notes: &[Note], ids: &Ids, grid: f64, strength: f64) -> Vec<Note> {
    let g = if grid > 0.0 { grid } else { 1.0 };
    map_selected(notes, ids, |n| {
        n.start = (n.start + ((n.start / g).round() * g - n.start) * strength).max(0.0);
    })
}

pub fn humanize(
    notes: &[Note],
    ids: &Ids,
    timing: f64,
    velocity: f64,
    mut rng: impl FnMut() -> f64,
) -> Vec<Note> {
    map_selected(notes, ids, |n| {
        n.start = (n.start + (rng() * 2.0 - 1.0) * timing).max(0.0);
        n.vel = clamp_vel(n.vel + (rng() * 2.0 - 1.0) * velocity);
    })
}

pub fn legato(notes: &[Note], ids: &Ids) -> Vec<Note> {
    let mut starts: Vec<f64> = notes
        .iter()
        .filter(|n| ids.contains(&n.id))
        .map(|n| n.start)
        .collect();
    starts.sort_by(f64::total_cmp);
    starts.dedup();
    map_selected(notes, ids, |n| {
        if let Some(next) = starts.iter().find(|&&s| s > n.start) {
            n.len = next - n.start;
        }
    })
}

pub fn chop(notes: &[Note], ids: &Ids, size: f64) -> Vec<Note> {
    let piece = size.max(MIN_LEN);
    let (picked, mut out) = split(notes, ids);
    for n in &picked {
        let mut at = 0.0;
        while at < n.len - 1e-6 {
            out.push(fresh(n, n.start + at, piece.min(n.len - at)));
            at += piece;
        }
    }
    out
}

pub fn glue(notes: &[Note], ids: &Ids) -> Vec<Note> {
    let (picked, mut out) = split(notes, ids);
    // Keyed by pitch, in first-seen order like the web version's Map.
    let mut order: Vec<i64> = Vec::new();
    let mut by_pitch: HashMap<i64, Vec<Note>> = HashMap::new();
    for n in picked {
        let key = n.pitch.round() as i64;
        if !by_pitch.contains_key(&key) {
            order.push(key);
        }
        by_pitch.entry(key).or_default().push(n);
    }
    for key in order {
        let mut group = by_pitch.remove(&key).unwrap_or_default();
        group.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut it = group.into_iter();
        let Some(mut current) = it.next() else {
            continue;
        };
        for n in it {
            let end = current.start + current.len;
            if n.start <= end + 1e-6 {
                current.len = end.max(n.start + n.len) - current.start;
            } else {
                out.push(std::mem::replace(&mut current, n));
            }
        }
        out.push(current);
    }
    out
}

pub fn strum(notes: &[Note], ids: &Ids, spread: f64) -> Vec<Note> {
    let picked: Vec<Note> = notes
        .iter()
        .filter(|n| ids.contains(&n.id))
        .cloned()
        .collect();
    let mut offsets = HashMap::new();
    for chord in chords(&picked) {
        for (i, n) in chord.iter().enumerate() {
            offsets.insert(n.id.clone(), i as f64 * spread);
        }
    }
    map_selected(notes, ids, |n| {
        let shift = offsets
            .get(&n.id)
            .copied()
            .unwrap_or(0.0)
            .min((n.len - MIN_LEN).max(0.0));
        n.start += shift;
        n.len -= shift;
    })
}

pub fn arpeggiate(notes: &[Note], ids: &Ids, mode: ArpMode, rate: f64) -> Vec<Note> {
    let step = rate.max(MIN_LEN);
    let (picked, mut out) = split(notes, ids);
    for chord in chords(&picked) {
        if chord.len() < 2 {
            out.extend(chord);
            continue;
        }
        let order: Vec<&Note> = match mode {
            ArpMode::Up => chord.iter().collect(),
            ArpMode::Down => chord.iter().rev().collect(),
            ArpMode::UpDown => chord
                .iter()
                .chain(chord[1..chord.len() - 1].iter().rev())
                .collect(),
        };
        let length = chord
            .iter()
            .map(|n| n.len)
            .fold(f64::NEG_INFINITY, f64::max);
        let count = ((length / step + 1e-6).floor() as usize).max(1);
        for i in 0..count {
            out.push(fresh(
                order[i % order.len()],
                chord[0].start + i as f64 * step,
                step,
            ));
        }
    }
    out
}

pub fn flip_time(notes: &[Note], ids: &Ids) -> Vec<Note> {
    let picked: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    if picked.is_empty() {
        return notes.to_vec();
    }
    let (from, to) = span(&picked);
    map_selected(notes, ids, |n| n.start = from + (to - (n.start + n.len)))
}

pub fn flip_pitch(notes: &[Note], ids: &Ids) -> Vec<Note> {
    let pitches: Vec<f64> = notes
        .iter()
        .filter(|n| ids.contains(&n.id))
        .map(|n| n.pitch)
        .collect();
    if pitches.is_empty() {
        return notes.to_vec();
    }
    let sum = pitches.iter().copied().fold(f64::INFINITY, f64::min)
        + pitches.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    map_selected(notes, ids, |n| n.pitch = clamp_pitch(sum - n.pitch))
}

pub fn velocity_ramp(notes: &[Note], ids: &Ids, from: f64, to: f64) -> Vec<Note> {
    let mut ordered: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    ordered.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then(a.pitch.total_cmp(&b.pitch))
    });
    let index: HashMap<String, usize> = ordered
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();
    let last = ordered.len().saturating_sub(1).max(1) as f64;
    map_selected(notes, ids, |n| {
        let i = index.get(&n.id).copied().unwrap_or(0) as f64;
        n.vel = clamp_vel(from + (to - from) * i / last);
    })
}

pub fn snap_to_scale(notes: &[Note], ids: &Ids, root: i32, intervals: &[u8]) -> Vec<Note> {
    if intervals.is_empty() {
        return notes.to_vec();
    }
    let in_key = |p: i32| intervals.contains(&((p - root).rem_euclid(12) as u8));
    map_selected(notes, ids, |n| {
        let p = n.pitch.round() as i32;
        if in_key(p) {
            return;
        }
        for d in 1..=6 {
            if p - d >= 0 && in_key(p - d) {
                n.pitch = (p - d) as f64;
                return;
            }
            if p + d <= 127 && in_key(p + d) {
                n.pitch = (p + d) as f64;
                return;
            }
        }
    })
}

pub fn transpose(notes: &[Note], ids: &Ids, semitones: f64) -> Vec<Note> {
    map_selected(notes, ids, |n| n.pitch = clamp_pitch(n.pitch + semitones))
}

pub fn nudge(notes: &[Note], ids: &Ids, steps: f64) -> Vec<Note> {
    map_selected(notes, ids, |n| n.start = (n.start + steps).max(0.0))
}

/// Ids of notes overlapping a step range and pitch range (either corner order).
pub fn notes_in_box(
    notes: &[Note],
    from_step: f64,
    to_step: f64,
    low_pitch: f64,
    high_pitch: f64,
) -> Ids {
    let (from, to) = (from_step.min(to_step), from_step.max(to_step));
    let (low, high) = (low_pitch.min(high_pitch), low_pitch.max(high_pitch));
    notes
        .iter()
        .filter(|n| n.start < to && n.start + n.len > from && n.pitch >= low && n.pitch <= high)
        .map(|n| n.id.clone())
        .collect()
}

pub fn copy(notes: &[Note], ids: &Ids) -> Vec<NoteShape> {
    let mut picked: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    picked.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then(a.pitch.total_cmp(&b.pitch))
    });
    let Some(first) = picked.first() else {
        return Vec::new();
    };
    let from = first.start;
    picked
        .iter()
        .map(|n| NoteShape {
            pitch: n.pitch,
            start: n.start - from,
            len: n.len,
            vel: n.vel,
        })
        .collect()
}

pub fn paste(notes: &[Note], clip: &[NoteShape], at: f64) -> (Vec<Note>, Ids) {
    let at = at.max(0.0);
    let added: Vec<Note> = clip
        .iter()
        .map(|s| Note {
            id: uid("n"),
            pitch: s.pitch,
            start: at + s.start,
            len: s.len,
            vel: s.vel,
            extra: Default::default(),
        })
        .collect();
    let ids = added.iter().map(|n| n.id.clone()).collect();
    let mut out = notes.to_vec();
    out.extend(added);
    (out, ids)
}

pub fn duplicate(notes: &[Note], ids: &Ids) -> (Vec<Note>, Ids) {
    let picked: Vec<&Note> = notes.iter().filter(|n| ids.contains(&n.id)).collect();
    if picked.is_empty() {
        return (notes.to_vec(), Ids::new());
    }
    let (_, to) = span(&picked);
    paste(notes, &copy(notes, ids), to)
}
