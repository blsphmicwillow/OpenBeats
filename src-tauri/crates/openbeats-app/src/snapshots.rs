//! Named project snapshots for the History tab (`src/lib/snapshots.ts`) and the
//! change list between a snapshot and the project now (`projectDiff.ts`).

use crate::model::Project;
use serde_json::Value;
use std::collections::HashMap;

pub const LIMIT: usize = 40;
/// Automatic snapshots are taken at most this often while editing.
pub const AUTO_EVERY_MS: u64 = 20_000;

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub id: String,
    pub label: String,
    /// Unix milliseconds.
    pub at: u64,
    pub project: Project,
}

/// Newest first, at most `LIMIT`, kept for this session only.
#[derive(Default)]
pub struct Snapshots {
    pub entries: Vec<Snapshot>,
    last_auto: u64,
    counter: u64,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Snapshots {
    pub fn capture(&mut self, project: &Project, label: &str, at: u64) -> &Snapshot {
        self.counter += 1;
        self.entries.insert(
            0,
            Snapshot {
                id: format!("snap-{at}-{}", self.counter),
                label: label.into(),
                at,
                project: project.clone(),
            },
        );
        self.entries.truncate(LIMIT);
        &self.entries[0]
    }

    /// Takes an "Auto" snapshot unless one was taken in the last 20 s.
    pub fn capture_if_due(&mut self, project: &Project, at: u64) -> bool {
        if at.saturating_sub(self.last_auto) < AUTO_EVERY_MS && self.last_auto != 0 {
            return false;
        }
        self.last_auto = at;
        self.capture(project, "Auto", at);
        true
    }

    pub fn get(&self, id: &str) -> Option<&Snapshot> {
        self.entries.iter().find(|s| s.id == id)
    }

    pub fn remove(&mut self, id: &str) {
        self.entries.retain(|s| s.id != id);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// One change: an English template (also the translation key) and its values.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub template: &'static str,
    pub vars: Vec<(&'static str, String)>,
}

fn r(v: f64, digits: i32) -> String {
    let p = 10f64.powi(digits);
    let x = (v * p).round() / p;
    if x.fract() == 0.0 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

fn db(gain: f64) -> String {
    if gain > 0.0 {
        r(20.0 * gain.log10(), 1)
    } else {
        "−∞".into()
    }
}

fn json<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// `diffProjects`: what changed from `before` to `after`, in the web's order.
pub fn diff(before: &Project, after: &Project) -> Vec<Change> {
    let mut out = Vec::new();
    let mut add = |template: &'static str, vars: Vec<(&'static str, String)>| {
        out.push(Change { template, vars })
    };
    let ft = |a: &str, b: &str| vec![("from", a.to_string()), ("to", b.to_string())];

    if before.name != after.name {
        add(
            "Project renamed: {from} → {to}",
            ft(&before.name, &after.name),
        );
    }
    if before.bpm != after.bpm {
        add(
            "Tempo {from} → {to} BPM",
            ft(&r(before.bpm, 2), &r(after.bpm, 2)),
        );
    }
    if before.swing != after.swing {
        add(
            "Swing {from}% → {to}%",
            ft(&r(before.swing * 100.0, 0), &r(after.swing * 100.0, 0)),
        );
    }
    if before.beats_per_bar != after.beats_per_bar || before.beat_unit != after.beat_unit {
        add(
            "Time signature {from} → {to}",
            ft(
                &format!("{}/{}", before.beats_per_bar, before.beat_unit),
                &format!("{}/{}", after.beats_per_bar, after.beat_unit),
            ),
        );
    }
    if before.master_gain != after.master_gain {
        add(
            "Master level {from} → {to} dB",
            ft(&db(before.master_gain), &db(after.master_gain)),
        );
    }

    let old: HashMap<&str, _> = before.channels.iter().map(|c| (c.id.as_str(), c)).collect();
    for c in &after.channels {
        let name = || vec![("name", c.name.clone())];
        let Some(o) = old.get(c.id.as_str()) else {
            add("Channel added: {name}", name());
            continue;
        };
        if o.name != c.name {
            add("Channel renamed: {from} → {to}", ft(&o.name, &c.name));
        }
        if o.preset != c.preset {
            add(
                "Channel {name}: instrument {from} → {to}",
                vec![
                    ("name", c.name.clone()),
                    ("from", o.preset.clone()),
                    ("to", c.preset.clone()),
                ],
            );
        }
        if o.gain != c.gain || o.pan != c.pan || o.mixer != c.mixer {
            add("Channel {name}: level, pan or routing changed", name());
        }
        if o.mute != c.mute || o.solo != c.solo {
            add("Channel {name}: mute or solo changed", name());
        }
    }
    for c in &before.channels {
        if !after.channels.iter().any(|x| x.id == c.id) {
            add("Channel removed: {name}", vec![("name", c.name.clone())]);
        }
    }

    let count = |p: &crate::model::Pattern| p.notes.values().map(Vec::len).sum::<usize>();
    for p in &after.patterns {
        let Some(o) = before.patterns.iter().find(|x| x.id == p.id) else {
            add("Pattern added: {name}", vec![("name", p.name.clone())]);
            continue;
        };
        if o.name != p.name {
            add("Pattern renamed: {from} → {to}", ft(&o.name, &p.name));
        }
        if o.bars != p.bars {
            add(
                "Pattern {name}: {from} → {to} bars",
                vec![
                    ("name", p.name.clone()),
                    ("from", o.bars.to_string()),
                    ("to", p.bars.to_string()),
                ],
            );
        }
        if count(o) != count(p) || json(&o.notes) != json(&p.notes) {
            add(
                "Pattern {name}: notes edited ({from} → {to})",
                vec![
                    ("name", p.name.clone()),
                    ("from", count(o).to_string()),
                    ("to", count(p).to_string()),
                ],
            );
        }
    }
    for p in &before.patterns {
        if !after.patterns.iter().any(|x| x.id == p.id) {
            add("Pattern removed: {name}", vec![("name", p.name.clone())]);
        }
    }

    for t in &after.tracks {
        match before.tracks.iter().find(|x| x.id == t.id) {
            None => add("Track added: {name}", vec![("name", t.name.clone())]),
            Some(o) if o.name != t.name => {
                add("Track renamed: {from} → {to}", ft(&o.name, &t.name))
            }
            _ => {}
        }
    }
    for t in &before.tracks {
        if !after.tracks.iter().any(|x| x.id == t.id) {
            add("Track removed: {name}", vec![("name", t.name.clone())]);
        }
    }

    if before.clips.len() != after.clips.len() {
        add(
            "Pattern clips: {from} → {to}",
            ft(
                &before.clips.len().to_string(),
                &after.clips.len().to_string(),
            ),
        );
    }
    let moved = after
        .clips
        .iter()
        .filter(|c| {
            before
                .clips
                .iter()
                .find(|o| o.id == c.id)
                .is_some_and(|o| json(o) != json(*c))
        })
        .count();
    if moved > 0 {
        add(
            "Pattern clips moved or resized: {count}",
            vec![("count", moved.to_string())],
        );
    }

    let (ba, aa) = (&before.audio_clips, &after.audio_clips);
    if ba.len() != aa.len() {
        add(
            "Audio clips: {from} → {to}",
            ft(&ba.len().to_string(), &aa.len().to_string()),
        );
    }
    let (mut moved_a, mut processed) = (0, 0);
    for c in aa {
        if let Some(o) = ba.iter().find(|o| o["id"] == c["id"]) {
            if o["media_ref"]["hash"] != c["media_ref"]["hash"] {
                processed += 1;
            } else if o != c {
                moved_a += 1;
            }
        }
    }
    if moved_a > 0 {
        add(
            "Audio clips moved, trimmed or faded: {count}",
            vec![("count", moved_a.to_string())],
        );
    }
    if processed > 0 {
        add(
            "Audio clips processed: {count}",
            vec![("count", processed.to_string())],
        );
    }
    if before.markers.len() != after.markers.len() {
        add(
            "Markers: {from} → {to}",
            ft(
                &before.markers.len().to_string(),
                &after.markers.len().to_string(),
            ),
        );
    }

    for s in &after.strips {
        let Some(o) = before.strips.iter().find(|x| x.id == s.id) else {
            add("Mixer strip added: {name}", vec![("name", s.name.clone())]);
            continue;
        };
        if o.effects.len() != s.effects.len() || json(&o.effects) != json(&s.effects) {
            add(
                "Mixer strip {name}: effects changed ({from} → {to})",
                vec![
                    ("name", s.name.clone()),
                    ("from", o.effects.len().to_string()),
                    ("to", s.effects.len().to_string()),
                ],
            );
        }
        if o.gain != s.gain
            || o.pan != s.pan
            || o.mute != s.mute
            || o.solo != s.solo
            || o.route != s.route
            || o.sends != s.sends
        {
            add(
                "Mixer strip {name}: level, pan, routing or sends changed",
                vec![("name", s.name.clone())],
            );
        }
    }
    for s in &before.strips {
        if !after.strips.iter().any(|x| x.id == s.id) {
            add(
                "Mixer strip removed: {name}",
                vec![("name", s.name.clone())],
            );
        }
    }
    out
}

/// A snapshot's time as local HH:MM:SS.
pub fn clock(at_ms: u64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(at_ms as i64)
        .single()
        .map(|t| t.format("%H:%M:%S").to_string())
        .unwrap_or_default()
}
