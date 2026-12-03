//! Editing operations on a project, ported from the actions in `src/store.ts`.
//! Each one changes the project only; the app records undo history around
//! them (see `history.rs`).

use crate::model::uid;
use crate::model::{
    AutomationLane, Channel, Clip, Note, Pattern, Project, Strip, Track, STEPS_PER_BAR,
};
use crate::presets;
use serde_json::{Map, Value};

/// Channel colours the store cycles through for new channels.
pub const CHANNEL_COLORS: [&str; 7] = [
    "#ff8a3d", "#ffc93c", "#6fd08c", "#4cc9f0", "#7b8cff", "#c77dff", "#ff6b9d",
];

/// `createStrip` in `src/model/defaults.ts`.
pub fn new_strip(id: u32, name: &str, color: &str) -> Strip {
    let lane = |target: &str| AutomationLane {
        target: target.into(),
        points: Vec::new(),
        extra: Map::new(),
    };
    let mut extra = Map::new();
    extra.insert("group".into(), Value::String(String::new()));
    extra.insert("collapsed".into(), Value::Bool(false));
    Strip {
        id,
        name: name.into(),
        color: color.into(),
        gain: if id == 0 { 0.9 } else { 0.8 },
        pan: 0.0,
        mute: false,
        solo: false,
        route: 0,
        sends: Vec::new(),
        effects: Vec::new(),
        automation: vec![lane("volume"), lane("pan")],
        sidechain: None,
        clap_plugin: Value::Null,
        extra,
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

impl Project {
    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels.iter().find(|c| c.id == id)
    }

    pub fn channel_mut(&mut self, id: &str) -> Option<&mut Channel> {
        self.channels.iter_mut().find(|c| c.id == id)
    }

    pub fn strip_mut(&mut self, id: u32) -> Option<&mut Strip> {
        self.strips.iter_mut().find(|s| s.id == id)
    }

    fn current_pattern_mut(&mut self) -> Option<&mut Pattern> {
        let id = self.current_pattern.clone();
        self.patterns.iter_mut().find(|p| p.id == id)
    }

    // ---- Channels (`addChannel`, `removeChannel`, `updateChannel`) ----

    /// Adds a channel with its own mixer strip, selects it and returns its id.
    pub fn add_channel(&mut self, preset_id: &str) -> String {
        let preset = presets::find(preset_id);
        let color = CHANNEL_COLORS[self.channels.len() % CHANNEL_COLORS.len()];
        let strip_id = self.strips.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let name = capitalise(preset_id);
        self.strips.push(new_strip(strip_id, &name, color));
        let mut extra = Map::new();
        extra.insert("unloaded".into(), Value::Bool(false));
        let id = uid("ch");
        self.channels.push(Channel {
            id: id.clone(),
            name,
            color: color.into(),
            preset: preset_id.into(),
            mixer: strip_id,
            gain: preset.gain,
            pan: 0.0,
            mute: false,
            solo: false,
            root: preset.root,
            tone: preset.tone,
            decay: preset.decay,
            attack: preset.attack,
            release: preset.release,
            step_len: 1.0,
            transpose: Some(0.0),
            extra,
        });
        self.selected_channel = Some(id.clone());
        id
    }

    /// Removes a channel, its notes in every pattern, and its strip when no
    /// other channel uses it.
    pub fn remove_channel(&mut self, id: &str) {
        let Some(channel) = self.channel(id).cloned() else {
            return;
        };
        self.channels.retain(|c| c.id != id);
        for pattern in &mut self.patterns {
            pattern.notes.remove(id);
        }
        let still_used = self.channels.iter().any(|c| c.mixer == channel.mixer);
        if !still_used && channel.mixer != 0 {
            self.strips.retain(|s| s.id != channel.mixer);
        }
        self.selected_channel = self.channels.first().map(|c| c.id.clone());
    }

    /// Switches a channel to another preset, taking the preset's sound settings.
    pub fn set_channel_preset(&mut self, id: &str, preset_id: &str) {
        let preset = presets::find(preset_id);
        if let Some(c) = self.channel_mut(id) {
            c.preset = preset.id.clone();
            c.root = preset.root;
            c.tone = preset.tone;
            c.decay = preset.decay;
            c.attack = preset.attack;
            c.release = preset.release;
        }
    }

    pub fn clear_channel_steps(&mut self, id: &str) {
        if let Some(p) = self.current_pattern_mut() {
            p.notes.insert(id.into(), Vec::new());
        }
    }

    // ---- Notes (`addNote`, `updateNote`, `removeNote`) ----

    pub fn notes(&self, channel: &str) -> &[Note] {
        self.current_pattern()
            .and_then(|p| p.notes.get(channel))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Replace one channel's notes in the current pattern (note tools).
    pub fn set_notes(&mut self, channel: &str, notes: Vec<Note>) {
        if let Some(p) = self.current_pattern_mut() {
            p.notes.insert(channel.into(), notes);
        }
    }

    pub fn add_note(
        &mut self,
        channel: &str,
        pitch: f64,
        start: f64,
        len: f64,
        vel: f64,
    ) -> String {
        let id = uid("n");
        if let Some(p) = self.current_pattern_mut() {
            p.notes.entry(channel.into()).or_default().push(Note {
                id: id.clone(),
                pitch: pitch.clamp(0.0, 127.0),
                start: start.max(0.0),
                len: len.max(0.25),
                vel: vel.clamp(0.0, 1.0),
                extra: Map::new(),
            });
        }
        id
    }

    pub fn note_mut(&mut self, channel: &str, id: &str) -> Option<&mut Note> {
        self.current_pattern_mut()?
            .notes
            .get_mut(channel)?
            .iter_mut()
            .find(|n| n.id == id)
    }

    pub fn move_note(&mut self, channel: &str, id: &str, start: f64, pitch: f64) {
        if let Some(n) = self.note_mut(channel, id) {
            n.start = start.max(0.0);
            n.pitch = pitch.clamp(0.0, 127.0);
        }
    }

    pub fn resize_note(&mut self, channel: &str, id: &str, len: f64) {
        if let Some(n) = self.note_mut(channel, id) {
            n.len = len.max(0.25);
        }
    }

    pub fn set_note_velocity(&mut self, channel: &str, id: &str, vel: f64) {
        if let Some(n) = self.note_mut(channel, id) {
            n.vel = vel.clamp(0.0, 1.0);
        }
    }

    pub fn remove_note(&mut self, channel: &str, id: &str) {
        if let Some(notes) = self
            .current_pattern_mut()
            .and_then(|p| p.notes.get_mut(channel))
        {
            notes.retain(|n| n.id != id);
        }
    }

    /// Moves every note of a channel in the current pattern by `semitones`.
    pub fn transpose_channel(&mut self, channel: &str, semitones: f64) {
        if let Some(notes) = self
            .current_pattern_mut()
            .and_then(|p| p.notes.get_mut(channel))
        {
            for n in notes {
                n.pitch = (n.pitch + semitones).clamp(0.0, 127.0);
            }
        }
    }

    // ---- Patterns (`addPattern`, `duplicatePattern`, `setPatternBars`, `removePattern`) ----

    pub fn add_pattern(&mut self) -> String {
        let id = uid("pat");
        self.patterns.push(Pattern {
            id: id.clone(),
            name: format!("Pattern {}", self.patterns.len() + 1),
            color: "#7b8cff".into(),
            bars: 2,
            notes: Default::default(),
            extra: Map::new(),
        });
        self.current_pattern = id.clone();
        id
    }

    pub fn duplicate_pattern(&mut self, id: &str) -> Option<String> {
        let mut clone = self.pattern(id)?.clone();
        clone.id = uid("pat");
        clone.name = format!("{} copy", clone.name);
        for notes in clone.notes.values_mut() {
            for n in notes {
                n.id = uid("n");
            }
        }
        let new_id = clone.id.clone();
        self.patterns.push(clone);
        self.current_pattern = new_id.clone();
        Some(new_id)
    }

    pub fn set_pattern_bars(&mut self, id: &str, bars: u32) {
        if let Some(p) = self.patterns.iter_mut().find(|p| p.id == id) {
            p.bars = bars.clamp(1, 64);
        }
    }

    pub fn rename_pattern(&mut self, id: &str, name: &str) {
        if let Some(p) = self.patterns.iter_mut().find(|p| p.id == id) {
            p.name = name.into();
        }
    }

    /// Removes a pattern and its playlist clips; the last pattern stays.
    pub fn remove_pattern(&mut self, id: &str) {
        if self.patterns.len() <= 1 {
            return;
        }
        self.patterns.retain(|p| p.id != id);
        self.clips.retain(|c| c.pattern != id);
        if self.current_pattern == id {
            self.current_pattern = self.patterns[0].id.clone();
        }
    }

    // ---- Playlist (`addTrack`, `addClip`, `updateClip`, `removeClip`) ----

    pub fn add_track(&mut self) {
        self.tracks.push(Track {
            id: uid("tr"),
            name: format!("Track {}", self.tracks.len() + 1),
            color: "#7b8cff".into(),
            mute: false,
            solo: false,
            height: 92.0,
            extra: Map::new(),
        });
    }

    pub fn add_clip(&mut self, pattern: &str, track: usize, start: f64, len: f64) -> String {
        while self.tracks.len() <= track {
            self.add_track();
        }
        let id = uid("clip");
        self.clips.push(Clip {
            id: id.clone(),
            pattern: pattern.into(),
            track,
            start: start.max(0.0),
            len: len.max(1.0),
            gain: None,
            pan: None,
            pitch: None,
            stretch: None,
            fade_in: None,
            fade_out: None,
            extra: Map::new(),
        });
        id
    }

    pub fn clip_mut(&mut self, id: &str) -> Option<&mut Clip> {
        self.clips.iter_mut().find(|c| c.id == id)
    }

    pub fn move_clip(&mut self, id: &str, start: f64, track: usize) {
        let tracks = self.tracks.len().max(1);
        if let Some(c) = self.clip_mut(id) {
            c.start = start.max(0.0);
            c.track = track.min(tracks - 1);
        }
    }

    pub fn resize_clip(&mut self, id: &str, len: f64) {
        if let Some(c) = self.clip_mut(id) {
            c.len = len.max(1.0);
        }
    }

    pub fn remove_clip(&mut self, id: &str) {
        self.clips.retain(|c| c.id != id);
    }

    // ---- Audio clips (`audioClip.ts`; ticks: 120 per step) ----

    /// Places imported media on a track (`createAudioClipFromDrop`).
    pub fn add_audio_clip(
        &mut self,
        media: &crate::media::Imported,
        track: usize,
        start_tick: f64,
    ) -> String {
        let id = uid("ac");
        let ticks = (media.seconds.max(0.0) * self.bpm * crate::media::TICKS_PER_BEAT / 60.0)
            .round()
            .max(1.0);
        while self.tracks.len() <= track {
            self.add_track();
        }
        self.audio_clips.push(serde_json::json!({
            "id": id, "sample_id": uid("smp"), "media_ref": media.media_ref,
            "start_tick": start_tick.round().max(0.0), "length_ticks": ticks, "source_offset_ticks": 0,
            "gain": 1, "pan": 0, "pitch_cents": 0, "stretch_ratio": 1, "fade_in": 0, "fade_out": 0,
            "reversed": false, "normalized": false, "loop_mode": "off", "name": media.name, "track": track,
        }));
        id
    }

    pub fn audio_clip_mut(&mut self, id: &str) -> Option<&mut Map<String, Value>> {
        self.audio_clips
            .iter_mut()
            .filter_map(Value::as_object_mut)
            .find(|c| c.get("id").and_then(Value::as_str) == Some(id))
    }

    /// Sets one field, clamped to the ranges `clampAudioClip` keeps.
    pub fn set_audio_clip(&mut self, id: &str, key: &str, value: Value) {
        let value = match (key, value.as_f64()) {
            ("start_tick" | "fade_in" | "fade_out" | "source_offset_ticks", Some(v)) => {
                Value::from(v.round().max(0.0))
            }
            ("length_ticks", Some(v)) => Value::from(v.round().max(1.0)),
            ("gain", Some(v)) => Value::from(v.clamp(0.0, 4.0)),
            ("pan", Some(v)) => Value::from(v.clamp(-1.0, 1.0)),
            ("track", Some(v)) => Value::from(v.max(0.0).floor() as u64),
            _ => value,
        };
        if let Some(c) = self.audio_clip_mut(id) {
            c.insert(key.into(), value);
        }
    }

    pub fn move_audio_clip(&mut self, id: &str, start_tick: f64, track: usize) {
        while self.tracks.len() <= track {
            self.add_track();
        }
        self.set_audio_clip(id, "start_tick", start_tick.into());
        self.set_audio_clip(id, "track", (track as f64).into());
    }

    pub fn remove_audio_clip(&mut self, id: &str) {
        self.audio_clips.retain(|c| c["id"].as_str() != Some(id));
    }

    /// Length of a pattern in steps, the default length of its new clips.
    pub fn pattern_len(&self, id: &str) -> f64 {
        self.pattern(id)
            .map(|p| p.bars * STEPS_PER_BAR)
            .unwrap_or(STEPS_PER_BAR) as f64
    }

    // ---- Mixer ----

    pub fn toggle_effect_bypass(&mut self, strip: u32, effect: &str) {
        if let Some(fx) = self
            .strip_mut(strip)
            .and_then(|s| s.effects.iter_mut().find(|e| e.id == effect))
        {
            fx.bypass = !fx.bypass;
        }
    }
}
