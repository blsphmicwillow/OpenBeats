//! The `.obeats` project model, mirroring `src/model/types.ts`.
//!
//! Every struct keeps the fields it does not model yet in `extra`, so a
//! project opened and saved here is written back with nothing lost while the
//! port is incomplete. Sections the GPUI app does not edit yet (tracks,
//! clips, markers, audio clips, session) stay as raw JSON.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const STEPS_PER_BAR: u32 = 16;
pub const FILE_FORMAT: &str = "openbeats-project";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ProjectFile {
    pub format: String,
    pub version: u32,
    pub project: Project,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Note {
    pub id: String,
    pub pitch: f64,
    pub start: f64,
    pub len: f64,
    pub vel: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub color: String,
    pub preset: String,
    pub mixer: u32,
    pub gain: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub root: f64,
    pub tone: f64,
    pub decay: f64,
    pub attack: f64,
    pub release: f64,
    pub step_len: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transpose: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Pattern {
    pub id: String,
    pub name: String,
    pub color: String,
    pub bars: u32,
    /// Notes per channel id. Ordered so saving is deterministic.
    pub notes: BTreeMap<String, Vec<Note>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub color: String,
    pub mute: bool,
    pub solo: bool,
    pub height: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A pattern placed on the playlist. Positions and lengths are in steps.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub id: String,
    pub pattern: String,
    pub track: usize,
    pub start: f64,
    pub len: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_in: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_out: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Effect {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub bypass: bool,
    #[serde(default)]
    pub params: BTreeMap<String, f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct AutomationPoint {
    pub step: f64,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct AutomationLane {
    pub target: String,
    #[serde(default)]
    pub points: Vec<AutomationPoint>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Sidechain {
    pub from: u32,
    pub amount: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Strip {
    pub id: u32,
    pub name: String,
    pub color: String,
    pub gain: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub route: u32,
    #[serde(default)]
    pub sends: Vec<Value>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub automation: Vec<AutomationLane>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidechain: Option<Sidechain>,
    /// Kept as JSON; the engine reads it as-is.
    #[serde(default)]
    pub clap_plugin: Value,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub bpm: f64,
    pub swing: f64,
    pub beats_per_bar: u32,
    pub beat_unit: u32,
    pub channels: Vec<Channel>,
    pub patterns: Vec<Pattern>,
    pub tracks: Vec<Track>,
    pub clips: Vec<Clip>,
    pub markers: Vec<Value>,
    pub audio_clips: Vec<Value>,
    pub strips: Vec<Strip>,
    pub current_pattern: String,
    pub master_gain: f64,
    pub metronome: bool,
    #[serde(rename = "loop")]
    pub loop_enabled: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub selected_strip: u32,
    pub selected_channel: Option<String>,
    pub updated_at: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ProjectFile {
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: ProjectFile =
            serde_json::from_str(text).map_err(|e| format!("not an OpenBeats project: {e}"))?;
        if file.format != FILE_FORMAT {
            return Err(format!("unknown project format '{}'", file.format));
        }
        Ok(file)
    }

    pub fn new(project: Project) -> Self {
        Self {
            format: FILE_FORMAT.into(),
            version: 1,
            project,
        }
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).expect("project serializes")
    }
}

/// Short unique id in the same shape as the web app's `uid()`.
pub fn uid(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed) + 1;
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    format!("{prefix}_{}_{}", radix36(ms), radix36(n))
}

fn radix36(mut n: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

impl Project {
    pub fn pattern(&self, id: &str) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.id == id)
    }

    pub fn current_pattern(&self) -> Option<&Pattern> {
        self.pattern(&self.current_pattern)
    }

    /// Length of a pattern in 16th steps (at least one).
    pub fn pattern_steps(&self, id: &str) -> u32 {
        self.pattern(id).map(|p| p.bars).unwrap_or(1).max(1) * STEPS_PER_BAR
    }

    /// False when the channel is muted, or another channel is soloed.
    pub fn channel_audible(&self, id: &str) -> bool {
        let any_solo = self.channels.iter().any(|c| c.solo);
        match self.channels.iter().find(|c| c.id == id) {
            Some(c) if !c.mute => !any_solo || c.solo,
            _ => false,
        }
    }

    /// True when the current pattern has a note starting on `step` for the channel.
    pub fn step_on(&self, channel: &str, step: u32) -> bool {
        self.current_pattern()
            .and_then(|p| p.notes.get(channel))
            .is_some_and(|notes| notes.iter().any(|n| (n.start - step as f64).abs() < 0.01))
    }

    /// The channel rack's step toggle (store `toggleStep`): removes the note on
    /// that step, or adds one at the channel root for `stepLen`, velocity 0.85.
    pub fn toggle_step(&mut self, channel_id: &str, step: u32) {
        let Some(ch) = self.channels.iter().find(|c| c.id == channel_id) else {
            return;
        };
        let pitch = ch.root + ch.transpose.unwrap_or(0.0);
        let len = ch.step_len;
        let current = self.current_pattern.clone();
        let Some(pat) = self.patterns.iter_mut().find(|p| p.id == current) else {
            return;
        };
        let notes = pat.notes.entry(channel_id.to_string()).or_default();
        if let Some(i) = notes
            .iter()
            .position(|n| (n.start - step as f64).abs() < 0.01)
        {
            notes.remove(i);
        } else {
            notes.push(Note {
                id: uid("n"),
                pitch,
                start: step as f64,
                len,
                vel: 0.85,
                extra: Map::new(),
            });
        }
    }
}
