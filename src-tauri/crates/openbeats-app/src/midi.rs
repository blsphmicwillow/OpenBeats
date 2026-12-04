//! MIDI messages and recorded takes (`src/lib/midi.ts`), shared by the live
//! keyboard input and recording into the current pattern.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MidiEvent {
    On {
        pitch: u8,
        velocity: f64,
    },
    Off {
        pitch: u8,
    },
    Sustain {
        down: bool,
    },
    Cc {
        controller: u8,
        value: f64,
        channel: u8,
    },
}

/// `parseMidi`: note on (velocity 0 counts as off), note off, sustain, CC.
pub fn parse(bytes: &[u8]) -> Option<MidiEvent> {
    if bytes.len() < 3 {
        return None;
    }
    let status = bytes[0] & 0xf0;
    let (d1, d2) = (bytes[1] & 0x7f, bytes[2] & 0x7f);
    Some(match status {
        0x90 if d2 > 0 => MidiEvent::On {
            pitch: d1,
            velocity: d2 as f64 / 127.0,
        },
        0x80 | 0x90 => MidiEvent::Off { pitch: d1 },
        0xb0 if d1 == 64 => MidiEvent::Sustain { down: d2 >= 64 },
        0xb0 => MidiEvent::Cc {
            controller: d1,
            value: d2 as f64 / 127.0,
            channel: bytes[0] & 0x0f,
        },
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecordedNote {
    pub pitch: u8,
    pub start: f64,
    pub len: f64,
    pub vel: f64,
}

struct Sounding {
    start: f64,
    vel: f64,
    released: bool,
}

/// One recording pass (`MidiTake`): positions are fractional steps; with
/// `snap` > 0, starts and lengths round to the grid.
pub struct Take {
    snap: f64,
    sounding: BTreeMap<u8, Sounding>,
    pedal: bool,
}

impl Take {
    pub fn new(snap: f64) -> Self {
        Self {
            snap: snap.max(0.0),
            sounding: BTreeMap::new(),
            pedal: false,
        }
    }

    fn finish_note(&mut self, pitch: u8, at: f64) -> Option<RecordedNote> {
        let n = self.sounding.remove(&pitch)?;
        let raw = (at - n.start).max(0.0);
        if self.snap == 0.0 {
            return Some(RecordedNote {
                pitch,
                start: n.start,
                len: raw,
                vel: n.vel,
            });
        }
        let s = self.snap;
        Some(RecordedNote {
            pitch,
            start: ((n.start / s).round() * s).max(0.0),
            len: ((raw / s).round() * s).max(s),
            vel: n.vel,
        })
    }

    pub fn note_on(&mut self, pitch: u8, velocity: f64, at: f64) -> Vec<RecordedNote> {
        let ended = self.finish_note(pitch, at).into_iter().collect();
        self.sounding.insert(
            pitch,
            Sounding {
                start: at,
                vel: velocity,
                released: false,
            },
        );
        ended
    }

    pub fn note_off(&mut self, pitch: u8, at: f64) -> Vec<RecordedNote> {
        match self.sounding.get_mut(&pitch) {
            None => Vec::new(),
            Some(n) if self.pedal => {
                n.released = true;
                Vec::new()
            }
            Some(_) => self.finish_note(pitch, at).into_iter().collect(),
        }
    }

    pub fn sustain(&mut self, down: bool, at: f64) -> Vec<RecordedNote> {
        self.pedal = down;
        if down {
            return Vec::new();
        }
        let released: Vec<u8> = self
            .sounding
            .iter()
            .filter(|(_, n)| n.released)
            .map(|(p, _)| *p)
            .collect();
        released
            .into_iter()
            .filter_map(|p| self.finish_note(p, at))
            .collect()
    }

    pub fn finish(&mut self, at: f64) -> Vec<RecordedNote> {
        let held: Vec<u8> = self.sounding.keys().copied().collect();
        held.into_iter()
            .filter_map(|p| self.finish_note(p, at))
            .collect()
    }
}

// ---- MIDI learn (`src/model/midiLearn.ts`) ----
//
// Links live in the project as `midiLinks`: [{controller, midiChannel,
// target: {kind: "strip"|"channel", id, param}}].

use crate::model::Project;
use serde_json::{json, Value};

/// A knob a controller can drive.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Strip { id: u32, param: &'static str },
    Channel { id: String, param: &'static str },
}

impl Target {
    pub fn to_json(&self) -> Value {
        match self {
            Target::Strip { id, param } => json!({"kind": "strip", "id": id, "param": param}),
            Target::Channel { id, param } => json!({"kind": "channel", "id": id, "param": param}),
        }
    }

    fn param(&self) -> &'static str {
        match self {
            Target::Strip { param, .. } | Target::Channel { param, .. } => param,
        }
    }

    /// `ccToValue`: 0..1 to the parameter range; pan's middle snaps to centre.
    pub fn value(&self, cc: f64) -> f64 {
        let (min, max) = match self.param() {
            "pan" => (-1.0, 1.0),
            "tone" => (0.0, 1.0),
            _ => (0.0, 1.3),
        };
        let v = cc.clamp(0.0, 1.0);
        if self.param() == "pan" && (v * 127.0 - 64.0).abs() < 0.5 {
            return 0.0;
        }
        ((min + v * (max - min)) * 10_000.0).round() / 10_000.0
    }

    fn from_json(v: &Value) -> Option<Target> {
        let param = match v["param"].as_str()? {
            "gain" => "gain",
            "pan" => "pan",
            "tone" => "tone",
            _ => return None,
        };
        match v["kind"].as_str()? {
            "strip" if param != "tone" => Some(Target::Strip {
                id: v["id"].as_u64()? as u32,
                param,
            }),
            "channel" => Some(Target::Channel {
                id: v["id"].as_str()?.into(),
                param,
            }),
            _ => None,
        }
    }
}

fn links(project: &Project) -> Vec<Value> {
    project
        .extra
        .get("midiLinks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// `learnLink`: replaces any link to the same target or from the same CC.
pub fn learn(project: &mut Project, controller: u8, channel: u8, target: &Target) {
    let t = target.to_json();
    let mut list: Vec<Value> = links(project)
        .into_iter()
        .filter(|l| {
            l["target"] != t && !(l["controller"] == controller && l["midiChannel"] == channel)
        })
        .collect();
    list.push(json!({"controller": controller, "midiChannel": channel, "target": t}));
    project.extra.insert("midiLinks".into(), Value::Array(list));
}

pub fn unlink(project: &mut Project, target: &Target) {
    let t = target.to_json();
    let list: Vec<Value> = links(project)
        .into_iter()
        .filter(|l| l["target"] != t)
        .collect();
    project.extra.insert("midiLinks".into(), Value::Array(list));
}

/// `linkLabel` for a target's link, if it has one.
pub fn link_label(project: &Project, target: &Target) -> Option<String> {
    let t = target.to_json();
    links(project)
        .into_iter()
        .find(|l| l["target"] == t)
        .map(|l| {
            format!(
                "CC {} · ch {}",
                l["controller"].as_u64().unwrap_or(0),
                l["midiChannel"].as_u64().unwrap_or(0) + 1
            )
        })
}

/// Applies a CC to every linked knob. Returns true when something changed.
pub fn apply_cc(project: &mut Project, controller: u8, channel: u8, value: f64) -> bool {
    let mut changed = false;
    for l in links(project) {
        if l["controller"] != controller || l["midiChannel"] != channel {
            continue;
        }
        let Some(target) = Target::from_json(&l["target"]) else {
            continue;
        };
        let v = target.value(value);
        match &target {
            Target::Strip { id, param } => {
                if let Some(s) = project.strip_mut(*id) {
                    if *param == "pan" {
                        s.pan = v
                    } else {
                        s.gain = v
                    }
                    changed = true;
                }
            }
            Target::Channel { id, param } => {
                if let Some(c) = project.channel_mut(id) {
                    match *param {
                        "pan" => c.pan = v,
                        "tone" => c.tone = v,
                        _ => c.gain = v,
                    }
                    changed = true;
                }
            }
        }
    }
    changed
}
