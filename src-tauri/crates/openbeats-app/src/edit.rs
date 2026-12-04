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

    pub(crate) fn current_pattern_mut(&mut self) -> Option<&mut Pattern> {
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

    /// `duplicateChannel`: a copy with its own strip (same effects) and notes.
    pub fn duplicate_channel(&mut self, id: &str) -> Option<String> {
        let source = self.channel(id).cloned()?;
        let strip_id = self.strips.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let mut clone = source.clone();
        clone.id = uid("ch");
        clone.name = format!("{} copy", source.name);
        clone.mixer = strip_id;
        let mut strip = new_strip(strip_id, &clone.name, &clone.color);
        if source.mixer != 0 {
            if let Some(src) = self.strips.iter().find(|s| s.id == source.mixer) {
                strip.effects = src.effects.clone();
                for fx in &mut strip.effects {
                    fx.id = uid("fx");
                }
            }
        }
        self.strips.push(strip);
        for pattern in &mut self.patterns {
            if let Some(notes) = pattern.notes.get(id).cloned() {
                let copies = notes
                    .into_iter()
                    .map(|mut n| {
                        n.id = uid("n");
                        n
                    })
                    .collect();
                pattern.notes.insert(clone.id.clone(), copies);
            }
        }
        let new_id = clone.id.clone();
        self.channels.push(clone);
        self.selected_channel = Some(new_id.clone());
        Some(new_id)
    }

    /// `addLinkedChannel`: a channel with its own playlist track and mixer strip.
    pub fn add_linked_channel(&mut self, preset_id: &str) -> String {
        let id = self.add_channel(preset_id);
        let ch = self.channel(&id).cloned().expect("just added");
        self.tracks.push(Track {
            id: uid("tr"),
            name: ch.name.clone(),
            color: ch.color.clone(),
            mute: false,
            solo: false,
            height: 92.0,
            extra: Map::new(),
        });
        self.selected_strip = ch.mixer;
        id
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

    /// Step graph (`stepGraph.ts`): the loudest note starting on `step`.
    pub fn step_velocity(&self, channel: &str, step: u32) -> Option<f64> {
        self.notes(channel)
            .iter()
            .filter(|n| (n.start - step as f64).abs() < 0.01)
            .map(|n| n.vel)
            .fold(None, |a: Option<f64>, v| Some(a.map_or(v, |a| a.max(v))))
    }

    /// Sets every note on `step` to `vel` (0.02..1, to 3 places); empty steps stay empty.
    pub fn set_step_velocity(&mut self, channel: &str, step: u32, vel: f64) {
        let vel = (vel.clamp(0.02, 1.0) * 1000.0).round() / 1000.0;
        if let Some(notes) = self
            .current_pattern_mut()
            .and_then(|p| p.notes.get_mut(channel))
        {
            for n in notes
                .iter_mut()
                .filter(|n| (n.start - step as f64).abs() < 0.01)
            {
                n.vel = vel;
            }
        }
    }

    /// Writes recorded MIDI notes into the current pattern, wrapped into its
    /// length (`writeTakeNotes`).
    pub fn write_take(&mut self, channel: &str, notes: &[crate::midi::RecordedNote]) {
        let length = self.pattern_steps(&self.current_pattern).max(1) as f64;
        if let Some(p) = self.current_pattern_mut() {
            let list = p.notes.entry(channel.into()).or_default();
            for n in notes {
                list.push(Note {
                    id: uid("n"),
                    pitch: n.pitch as f64,
                    start: n.start.rem_euclid(length),
                    len: n.len,
                    vel: n.vel,
                    extra: Map::new(),
                });
            }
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

    /// Splits a pattern or audio clip at `at` (steps) into two clips
    /// (`splitClipAt`). Returns false when `at` is not inside the clip.
    pub fn split_clip_at(&mut self, id: &str, at: f64) -> bool {
        let at = at.round();
        if let Some(i) = self.clips.iter().position(|c| c.id == id) {
            let c = self.clips[i].clone();
            let end = c.start + c.len;
            if at <= c.start || at >= end {
                return false;
            }
            let (left_len, right_len) = (at - c.start, end - at);
            let mut left = c.clone();
            left.id = uid("clip");
            left.len = left_len;
            left.fade_in = c.fade_in.map(|v| v.min(left_len));
            left.fade_out = None;
            let mut right = c.clone();
            right.id = uid("clip");
            right.start = at;
            right.len = right_len;
            right.fade_in = None;
            right.fade_out = c.fade_out.map(|v| v.min(right_len));
            self.clips.splice(i..=i, [left, right]);
            return true;
        }
        let Some(i) = self.audio_clips.iter().position(|c| c["id"] == id) else {
            return false;
        };
        let c = self.audio_clips[i].clone();
        let num = |k: &str| c[k].as_f64().unwrap_or(0.0);
        let at = at * crate::media::TICKS_PER_STEP;
        let (start, len) = (num("start_tick"), num("length_ticks"));
        if at <= start || at >= start + len {
            return false;
        }
        let (left_len, right_len) = (at - start, start + len - at);
        let offset = num("source_offset_ticks").max(0.0);
        let mut left = c.clone();
        left["id"] = uid("ac").into();
        left["length_ticks"] = left_len.into();
        left["source_offset_ticks"] = offset.into();
        left["fade_in"] = num("fade_in").min(left_len).into();
        left["fade_out"] = 0.0.into();
        let mut right = c.clone();
        right["id"] = uid("ac").into();
        right["start_tick"] = at.into();
        right["length_ticks"] = right_len.into();
        right["source_offset_ticks"] = (offset + left_len).into();
        right["fade_in"] = 0.0.into();
        right["fade_out"] = num("fade_out").min(right_len).into();
        self.audio_clips.splice(i..=i, [left, right]);
        true
    }

    /// Copies a pattern clip to `at` (steps), clamped to an existing track
    /// (`pasteClipAt`). Returns the new clip's id.
    pub fn paste_clip(&mut self, clip: &Clip, at: f64) -> Option<String> {
        self.pattern(&clip.pattern)?;
        let mut c = clip.clone();
        c.id = uid("clip");
        c.start = at.round().max(0.0);
        c.track = c.track.min(self.tracks.len().saturating_sub(1));
        let id = c.id.clone();
        self.clips.push(c);
        Some(id)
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

    /// `addStrip`: a new insert strip after the highest id; returns its id.
    pub fn add_strip(&mut self) -> u32 {
        let id = self.strips.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.strips
            .push(new_strip(id, &format!("Insert {id}"), "#8ecae6"));
        id
    }

    /// `removeStrip`: channels, routes and sends that used it fall back to master.
    pub fn remove_strip(&mut self, id: u32) {
        if id == 0 {
            return;
        }
        self.strips.retain(|s| s.id != id);
        for c in &mut self.channels {
            if c.mixer == id {
                c.mixer = 0;
            }
        }
        for s in &mut self.strips {
            if s.route == id {
                s.route = 0;
            }
            s.sends.retain(|x| x["to"].as_u64() != Some(id as u64));
            if s.sidechain.as_ref().is_some_and(|sc| sc.from == id) {
                s.sidechain = None;
            }
        }
    }

    /// `routeIsSafe`: false when sending `strip` to `target` would loop back.
    pub fn route_is_safe(&self, strip: u32, target: u32) -> bool {
        if target == strip {
            return false;
        }
        let mut cursor = target;
        for _ in 0..64 {
            if cursor == 0 {
                return true;
            }
            if cursor == strip {
                return false;
            }
            match self.strips.iter().find(|s| s.id == cursor) {
                Some(s) => cursor = s.route,
                None => return true,
            }
        }
        true
    }

    /// `setRoute`; returns false (and changes nothing) for a feedback loop.
    pub fn set_route(&mut self, strip: u32, target: u32) -> bool {
        if strip == 0 || !self.route_is_safe(strip, target) {
            return false;
        }
        if let Some(s) = self.strip_mut(strip) {
            s.route = target;
        }
        true
    }

    /// `addSend` at 25%; false for a loop or a send that already exists.
    pub fn add_send(&mut self, strip: u32, to: u32) -> bool {
        if to == strip || !self.route_is_safe(strip, to) {
            return false;
        }
        match self.strip_mut(strip) {
            Some(s) if !s.sends.iter().any(|x| x["to"].as_u64() == Some(to as u64)) => {
                s.sends.push(serde_json::json!({"to": to, "amount": 0.25}));
                true
            }
            _ => false,
        }
    }

    pub fn set_send(&mut self, strip: u32, index: usize, amount: f64) {
        if let Some(send) = self.strip_mut(strip).and_then(|s| s.sends.get_mut(index)) {
            send["amount"] = amount.clamp(0.0, 1.0).into();
        }
    }

    pub fn remove_send(&mut self, strip: u32, index: usize) {
        if let Some(s) = self.strip_mut(strip) {
            if index < s.sends.len() {
                s.sends.remove(index);
            }
        }
    }

    /// Sidechain ducking: `strip` dips while `from` plays; `None` turns it off.
    pub fn set_sidechain(&mut self, strip: u32, from: Option<u32>, amount: f64) {
        if let Some(s) = self.strip_mut(strip) {
            s.sidechain = from
                .filter(|f| *f != strip)
                .map(|from| crate::model::Sidechain {
                    from,
                    amount: amount.clamp(0.0, 1.0),
                    extra: Default::default(),
                });
        }
    }

    pub fn add_effect(&mut self, strip: u32, kind: &str) -> Option<String> {
        let fx = crate::effects::create(kind)?;
        let id = fx.id.clone();
        self.strip_mut(strip)?.effects.push(fx);
        Some(id)
    }

    pub fn remove_effect(&mut self, strip: u32, effect: &str) {
        if let Some(s) = self.strip_mut(strip) {
            s.effects.retain(|e| e.id != effect);
        }
    }

    /// Moves an insert up (-1) or down (+1) the chain.
    pub fn move_effect(&mut self, strip: u32, effect: &str, by: i32) {
        if let Some(s) = self.strip_mut(strip) {
            if let Some(i) = s.effects.iter().position(|e| e.id == effect) {
                let j = (i as i32 + by).clamp(0, s.effects.len() as i32 - 1) as usize;
                s.effects.swap(i, j);
            }
        }
    }

    /// `updateEffect` for one parameter, clamped to its definition's range.
    pub fn set_effect_param(&mut self, strip: u32, effect: &str, key: &str, value: f64) {
        if let Some(fx) = self
            .strip_mut(strip)
            .and_then(|s| s.effects.iter_mut().find(|e| e.id == effect))
        {
            let v = crate::effects::find(&fx.kind)
                .and_then(|d| d.params.iter().find(|p| p.key == key))
                .map_or(value, |p| value.clamp(p.min, p.max));
            fx.params.insert(key.into(), v);
        }
    }

    pub fn set_channel_strip(&mut self, channel: &str, strip: u32) {
        if self.strips.iter().any(|s| s.id == strip) {
            if let Some(c) = self.channel_mut(channel) {
                c.mixer = strip;
            }
        }
    }

    pub fn toggle_effect_bypass(&mut self, strip: u32, effect: &str) {
        if let Some(fx) = self
            .strip_mut(strip)
            .and_then(|s| s.effects.iter_mut().find(|e| e.id == effect))
        {
            fx.bypass = !fx.bypass;
        }
    }
}

/// A playlist marker: an arrangement landmark in 16th steps.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub id: String,
    pub name: String,
    pub start: f64,
}

impl Project {
    /// Markers sorted by position; malformed entries are skipped.
    pub fn marker_list(&self) -> Vec<Marker> {
        let mut out: Vec<Marker> = self
            .markers
            .iter()
            .filter_map(|m| {
                Some(Marker {
                    id: m["id"].as_str()?.to_string(),
                    name: m["name"].as_str().unwrap_or("Marker").to_string(),
                    start: m["start"].as_f64().unwrap_or(0.0).max(0.0),
                })
            })
            .collect();
        out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.name.cmp(&b.name)));
        out
    }

    fn sort_markers(&mut self) {
        self.markers.sort_by(|a, b| {
            a["start"]
                .as_f64()
                .unwrap_or(0.0)
                .total_cmp(&b["start"].as_f64().unwrap_or(0.0))
        });
    }

    pub fn add_marker(&mut self, step: f64) -> String {
        let id = uid("mk");
        let name = format!("Marker {}", self.markers.len() + 1);
        self.markers
            .push(serde_json::json!({ "id": id, "name": name, "start": step.max(0.0).round() }));
        self.sort_markers();
        id
    }

    fn marker_mut(&mut self, id: &str) -> Option<&mut Map<String, Value>> {
        self.markers
            .iter_mut()
            .filter_map(Value::as_object_mut)
            .find(|m| m.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn move_marker(&mut self, id: &str, step: f64) {
        if let Some(m) = self.marker_mut(id) {
            m.insert("start".into(), step.max(0.0).round().into());
        }
        self.sort_markers();
    }

    pub fn rename_marker(&mut self, id: &str, name: &str) {
        let name: String = name.trim().chars().take(64).collect();
        if let Some(m) = self.marker_mut(id) {
            m.insert(
                "name".into(),
                if name.is_empty() {
                    "Marker".into()
                } else {
                    name
                }
                .into(),
            );
        }
    }

    pub fn remove_marker(&mut self, id: &str) {
        self.markers.retain(|m| m["id"].as_str() != Some(id));
    }

    /// The nearest marker after (`dir > 0`) or before the step.
    pub fn neighbour_marker(&self, step: f64, dir: i32) -> Option<Marker> {
        let list = self.marker_list();
        if dir > 0 {
            list.into_iter().find(|m| m.start > step + 0.001)
        } else {
            list.into_iter().rev().find(|m| m.start < step - 0.001)
        }
    }

    /// Loops from a marker to the next one (at least a bar), or to the song end.
    pub fn loop_from_marker(&mut self, id: &str) -> bool {
        let list = self.marker_list();
        let Some(i) = list.iter().position(|m| m.id == id) else {
            return false;
        };
        let start = list[i].start;
        let fallback = crate::playback::song_steps(self) as f64;
        let end = (start + 16.0).max(list.get(i + 1).map_or(fallback, |m| m.start));
        self.set_loop(start, end);
        self.loop_enabled = true;
        true
    }

    /// Sets the loop window; the end is kept at least one step after the start.
    pub fn set_loop(&mut self, start: f64, end: f64) {
        let (a, b) = if end < start {
            (end, start)
        } else {
            (start, end)
        };
        self.loop_start = a.max(0.0).round();
        self.loop_end = b.round().max(self.loop_start + 1.0);
    }
}

impl Project {
    /// Loads a one-shot sample onto a channel, which then plays it pitched
    /// from its root note.
    pub fn load_sample(&mut self, channel: &str, sample: &crate::media::Imported) {
        let Some(c) = self.channels.iter_mut().find(|c| c.id == channel) else {
            return;
        };
        let stem = sample
            .name
            .rsplit_once('.')
            .map_or(sample.name.as_str(), |(s, _)| s);
        c.preset = "sample".into();
        c.name = stem.chars().take(32).collect();
        c.root = 60.0;
        c.extra.insert(
            "sample".into(),
            serde_json::json!({
                "id": uid("smp"), "name": sample.name, "root": 60,
                "media_ref": sample.media_ref,
            }),
        );
    }

    /// Adds a new channel playing the sample.
    pub fn add_sample_channel(&mut self, sample: &crate::media::Imported) -> String {
        let id = self.add_channel("sample");
        self.load_sample(&id, sample);
        let name = self
            .channel(&id)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        if let Some(strip) = self
            .channel(&id)
            .map(|c| c.mixer)
            .and_then(|m| self.strips.iter_mut().find(|s| s.id == m))
        {
            strip.name = name;
        }
        id
    }
}
