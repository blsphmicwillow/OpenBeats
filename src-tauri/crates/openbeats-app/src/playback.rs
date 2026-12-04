//! Project → engine snapshot, ported from `buildPlaybackSnapshot` in
//! `src/lib/nativeAudio.ts` (pattern mode). The output is the same JSON the
//! Tauri shell sends to `start_playback`, so both front ends drive the engine
//! identically; `tests/playback.rs` checks it against the TypeScript output.
//!
//! Not yet ported: playlist audio clips (they need the media cache) and
//! frozen strips, which play live until the freeze port lands.

use crate::model::{Note, Project, Strip, STEPS_PER_BAR};
use crate::step_logic;
use openbeats_audio::sequencer::PlaybackProject;
use serde_json::{json, Value};

fn param(strip_fx: &std::collections::BTreeMap<String, f64>, key: &str, fallback: f64) -> f64 {
    strip_fx.get(key).copied().unwrap_or(fallback)
}

/// MIDI numbers go to the engine as integers (it reads them as `u8`).
fn midi(value: f64) -> u8 {
    value.round().clamp(0.0, 127.0) as u8
}

/// Effect chain of a mixer strip as engine inserts (`nativeInserts`).
pub fn inserts(project: &Project, mixer: u32) -> Vec<Value> {
    let Some(strip) = project.strips.iter().find(|s| s.id == mixer) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for effect in strip.effects.iter().filter(|e| !e.bypass) {
        let p = &effect.params;
        let v = match effect.kind.as_str() {
            "eq3" => {
                json!({"kind": "eq3", "low_db": param(p, "low", 0.0), "mid_db": param(p, "mid", 0.0),
                "high_db": param(p, "high", 0.0), "mid_hz": param(p, "freq", 1000.0)})
            }
            "comp" => json!({"kind": "compressor", "threshold_db": param(p, "threshold", -20.0),
                "ratio": param(p, "ratio", 4.0), "attack": param(p, "attack", 0.15),
                "release": param(p, "release", 0.35), "knee_db": param(p, "knee", 6.0),
                "makeup_db": param(p, "makeup", 0.0)}),
            "limiter" => json!({"kind": "limiter", "ceiling_db": param(p, "threshold", -1.0),
                "attack_ms": 1, "release_ms": (param(p, "release", 0.1) * 1000.0).max(1.0)}),
            "drive" => {
                json!({"kind": "drive", "amount": (param(p, "amount", 6.0) / 40.0).clamp(0.0, 1.0)})
            }
            "filter" => {
                json!({"kind": "lowpass", "cutoff_hz": 80.0 * 150f64.powf(param(p, "cutoff", 0.8))})
            }
            "eq10" => json!({"kind": "eq10",
                "gains": (0..10).map(|i| param(p, &format!("g{i}"), 0.0)).collect::<Vec<_>>()}),
            "reverb" => {
                json!({"kind": "reverb", "size": param(p, "size", 0.5), "decay": param(p, "decay", 0.55),
                "damp": param(p, "damp", 0.45), "mix": param(p, "mix", 0.25)})
            }
            "delay" => {
                json!({"kind": "delay", "time": param(p, "time", 0.32), "feedback": param(p, "feedback", 0.35),
                "tone": param(p, "tone", 0.5), "mix": param(p, "mix", 0.25)})
            }
            "chorus" => {
                json!({"kind": "chorus", "rate": param(p, "rate", 0.3), "depth": param(p, "depth", 0.4),
                "mix": param(p, "mix", 0.35)})
            }
            "phaser" => {
                json!({"kind": "phaser", "rate": param(p, "rate", 0.28), "depth": param(p, "depth", 0.5),
                "feedback": param(p, "feedback", 0.25), "mix": param(p, "mix", 0.5)})
            }
            "tremolo" => {
                json!({"kind": "tremolo", "rate": param(p, "rate", 0.35), "depth": param(p, "depth", 0.6)})
            }
            "autopan" => {
                json!({"kind": "autopan", "rate": param(p, "rate", 0.3), "depth": param(p, "depth", 0.7),
                "mix": param(p, "mix", 1.0)})
            }
            "ringmod" => {
                json!({"kind": "ringmod", "freq": param(p, "freq", 220.0), "tone": param(p, "tone", 0.6),
                "mix": param(p, "mix", 0.6)})
            }
            "bitcrush" => {
                json!({"kind": "bitcrush", "bits": param(p, "bits", 8.0), "tone": param(p, "tone", 0.55),
                "mix": param(p, "mix", 0.8)})
            }
            _ => continue,
        };
        out.push(v);
    }
    out
}

/// Volume automation of a strip as an engine gain lane (`nativeAutomation`).
pub fn automation(project: &Project, mixer: u32) -> Vec<Value> {
    let Some(strip) = project.strips.iter().find(|s| s.id == mixer) else {
        return Vec::new();
    };
    let Some(lane) = strip.automation.iter().find(|l| l.target == "volume") else {
        return Vec::new();
    };
    if lane.points.is_empty() {
        return Vec::new();
    }
    let points: Vec<Value> = lane
        .points
        .iter()
        .map(|pt| {
            let curve = match pt.curve.as_deref() {
                Some("hold") => "hold",
                Some("smooth") => "s_curve",
                _ => "linear",
            };
            json!({"time": pt.step, "value": (pt.value / 1.25).clamp(0.0, 1.0), "curve": curve})
        })
        .collect();
    vec![
        json!({"target": "gain", "default": strip.gain, "min": 0, "max": 1.25,
        "loop_len": null, "points": points}),
    ]
}

/// Pan automation of a strip as an engine lane (steps, -1..1), or null.
fn pan_lane(strip: &Strip) -> Value {
    let Some(lane) = strip
        .automation
        .iter()
        .find(|l| l.target == "pan" && !l.points.is_empty())
    else {
        return Value::Null;
    };
    let points: Vec<Value> = lane
        .points
        .iter()
        .map(|pt| {
            let curve = match pt.curve.as_deref() {
                Some("hold") => "hold",
                Some("smooth") => "s_curve",
                _ => "linear",
            };
            json!({"time": pt.step, "value": ((pt.value + 1.0) / 2.0).clamp(0.0, 1.0), "curve": curve})
        })
        .collect();
    json!({"target": "pan", "default": strip.pan, "min": -1, "max": 1, "loop_len": null, "points": points})
}

fn mixer_strip(strip: &Strip) -> Value {
    let sends: Vec<Value> = strip
        .sends
        .iter()
        .map(|s| {
            let mut s = s.clone();
            if let Value::Object(m) = &mut s {
                m.insert("pre_fader".into(), Value::Bool(false));
            }
            s
        })
        .collect();
    json!({
        "id": strip.id, "gain": strip.gain, "mute": strip.mute, "solo": strip.solo,
        "route": strip.route, "sends": sends,
        "sidechain": strip.sidechain.as_ref().map(|s| s.from),
        "sidechain_amount": strip.sidechain.as_ref().map(|s| s.amount).unwrap_or(0.0),
        "clap_plugin": strip.clap_plugin,
        "pan": strip.pan, "pan_lane": pan_lane(strip),
    })
}

/// Snapshot of the current pattern looping from `start_step`, as JSON.
/// `eventsAtPatternStep`: (channel, note, offset inside the step) for every
/// audible note that starts in `step`, after step logic for loop `iteration`.
pub fn events_at_pattern_step<'a>(
    project: &'a Project,
    pattern: &crate::model::Pattern,
    step: u32,
    iteration: i64,
    key: &str,
) -> Vec<(&'a str, Note, f64)> {
    let seed = step_logic::seed(project);
    let mut out = Vec::new();
    for channel in &project.channels {
        if !project.channel_audible(&channel.id) {
            continue;
        }
        let Some(list) = pattern.notes.get(&channel.id) else {
            continue;
        };
        for n in step_logic::resolve_notes(list, iteration, seed, key) {
            // Float noise next to a grid line snaps onto it.
            let near = n.start.round();
            let start = if (n.start - near).abs() < 0.001 {
                near
            } else {
                n.start
            };
            let offset = start - step as f64;
            if offset > -0.001 && offset < 0.999 {
                out.push((
                    channel.id.as_str(),
                    n,
                    if offset > 0.001 { offset } else { 0.0 },
                ));
            }
        }
    }
    out
}

/// Every audible note of `pattern` on loop `iteration`, after step logic,
/// with starts snapped onto the grid when within float noise of it.
pub fn resolved_pattern<'a>(
    project: &'a Project,
    pattern: &crate::model::Pattern,
    iteration: i64,
    key: &str,
) -> Vec<(&'a str, Note)> {
    let seed = step_logic::seed(project);
    let mut out = Vec::new();
    for channel in &project.channels {
        if !project.channel_audible(&channel.id) {
            continue;
        }
        for mut n in pattern
            .notes
            .get(&channel.id)
            .map(|l| step_logic::resolve_notes(l, iteration, seed, key))
            .unwrap_or_default()
        {
            let near = n.start.round();
            if (n.start - near).abs() < 0.001 {
                n.start = near;
            }
            out.push((channel.id.as_str(), n));
        }
    }
    out
}

pub fn pattern_snapshot_json(project: &Project, start_step: u32) -> Value {
    // Chance steps and trig conditions change from loop to loop, which the
    // engine does not know about: send enough loops unrolled to repeat.
    let len = project.pattern_steps(&project.current_pattern);
    let loops = step_logic::unroll_loops(project.current_pattern());
    let steps = len * loops;
    let mut notes = Vec::new();
    if let Some(pattern) = project.current_pattern() {
        for step in 0..steps {
            for e in events_at_pattern_step(project, pattern, step % len, (step / len) as i64, "") {
                notes.push(
                    json!({"channel": e.0, "pitch": midi(e.1.pitch), "start": step as f64 + e.2,
                    "len": e.1.len, "vel": e.1.vel, "gain": 1, "pan": 0}),
                );
            }
        }
    }
    let channels: Vec<Value> = project
        .channels
        .iter()
        .map(|c| {
            json!({"id": c.id, "preset": c.preset, "mixer": c.mixer,
                "inserts": inserts(project, c.mixer), "automation": automation(project, c.mixer),
                "gain": c.gain, "pan": c.pan, "mute": c.mute, "solo": c.solo, "root": midi(c.root),
                "attack": c.attack, "decay": c.decay, "release": c.release, "tone": c.tone})
        })
        .collect();
    json!({
        "bpm": project.bpm, "swing": project.swing, "master_gain": project.master_gain,
        "metronome": project.metronome, "steps": steps,
        "loop_enabled": project.loop_enabled, "loop_start": project.loop_start.max(0.0).round() as u32,
        "loop_end": project.loop_end.max(0.0).round() as u32,
        "start_step": start_step, "channels": channels, "notes": notes,
        "clips": [], "frozen_strips": [], "audio_clips": [],
        "mixer": {"strips": project.strips.iter().map(mixer_strip).collect::<Vec<_>>()},
        "patterns": [],
    })
}

/// `unrollClipPatterns`: for each clip whose pattern uses step logic, a
/// private pattern covering the whole clip with every loop resolved, keyed
/// by the clip id. Its id is `{pattern}~{clip}`.
pub fn unroll_clip_patterns(project: &Project) -> Vec<(String, crate::model::Pattern)> {
    let seed = step_logic::seed(project);
    let mut out = Vec::new();
    for clip in &project.clips {
        let Some(pattern) = project.pattern(&clip.pattern) else {
            continue;
        };
        if !step_logic::pattern_has_step_logic(pattern) {
            continue;
        }
        let len = project.pattern_steps(&pattern.id) as f64;
        let stretch = clip.stretch.filter(|s| *s > 0.05).unwrap_or(1.0);
        let cycles = (clip.len / (len * stretch)).ceil().max(1.0) as u32;
        let mut p = pattern.clone();
        p.id = format!("{}~{}", pattern.id, clip.id);
        p.bars = pattern.bars * cycles;
        for (channel, list) in p.notes.iter_mut() {
            let source = &pattern.notes[channel];
            *list = (0..cycles)
                .flat_map(|cycle| {
                    step_logic::resolve_notes(source, cycle as i64, seed, &clip.id)
                        .into_iter()
                        .map(move |mut n| {
                            n.start += cycle as f64 * len;
                            n
                        })
                })
                .collect();
        }
        out.push((clip.id.clone(), p));
    }
    out
}

/// Song length in steps (`songLengthSteps`): whole bars, at least four, and
/// at least to the loop end.
pub fn song_steps(project: &Project) -> u32 {
    let pattern_end = project
        .clips
        .iter()
        .map(|c| c.start + c.len)
        .fold(0.0, f64::max);
    let audio_end = project
        .audio_clips
        .iter()
        .map(|c| {
            let start = c["start_tick"].as_f64().unwrap_or(0.0);
            let len = c["length_ticks"].as_f64().unwrap_or(0.0);
            (start + len) / TICKS_PER_STEP
        })
        .fold(0.0, f64::max);
    let bar = STEPS_PER_BAR as f64;
    let minimum = if project.loop_end > 0.0 {
        project.loop_end
    } else {
        bar * 4.0
    };
    let end = pattern_end.max(audio_end).max(minimum);
    (bar * 4.0).max((end / bar).ceil() * bar) as u32
}

const TICKS_PER_STEP: f64 = 120.0;

/// Audio clips as the engine expects them (`buildPlaybackSnapshot`, song mode).
fn audio_clips_json(project: &Project) -> Vec<Value> {
    let any_solo = project.tracks.iter().any(|t| t.solo);
    project
        .audio_clips
        .iter()
        .filter_map(|c| {
            let r = &c["media_ref"];
            let ext = crate::media::extension(
                r["name"].as_str().unwrap_or(""),
                r["mime"].as_str().unwrap_or(""),
            )
            .ok()?;
            let track = c["track"].as_u64().unwrap_or(0) as usize;
            let t = project.tracks.get(track);
            let int = |k: &str| c[k].as_f64().unwrap_or(0.0).round().max(0.0) as u64;
            Some(json!({
                "id": c["id"], "media_hash": r["hash"], "media_ext": ext,
                "start_tick": int("start_tick"), "length_ticks": int("length_ticks"),
                "source_offset_ticks": int("source_offset_ticks"),
                "gain": c["gain"].as_f64().unwrap_or(1.0), "pan": c["pan"].as_f64().unwrap_or(0.0),
                "fade_in": int("fade_in"), "fade_out": int("fade_out"),
                "loop_mode": c["loop_mode"].as_str().unwrap_or("off"),
                "reversed": c["reversed"].as_bool() == Some(true),
                "normalized": c["normalized"].as_bool() == Some(true),
                "muted": t.is_some_and(|t| t.mute) || (any_solo && !t.is_some_and(|t| t.solo)),
            }))
        })
        .collect()
}

/// Snapshot of the whole playlist from `start_step` (`buildPlaybackSnapshot`
/// with `songMode`): clips are sent as clips and expanded by the engine.
pub fn song_snapshot_json(project: &Project, start_step: u32) -> Value {
    let mut snap = pattern_snapshot_json(project, start_step);
    snap["steps"] = json!(song_steps(project));
    snap["notes"] = json!([]);
    snap["audio_clips"] = json!(audio_clips_json(project));
    apply_freezes(project, &mut snap);
    if project.clips.is_empty() {
        return snap;
    }
    let unrolled = unroll_clip_patterns(project);
    let clips: Vec<Value> = project
        .clips
        .iter()
        .map(|c| {
            let stretch = c.stretch.filter(|s| *s > 0.05).unwrap_or(1.0);
            let pattern = if unrolled.iter().any(|(id, _)| id == &c.id) {
                format!("{}~{}", c.pattern, c.id)
            } else {
                c.pattern.clone()
            };
            json!({"id": c.id, "pattern": pattern, "track": c.track, "start": c.start, "len": c.len,
                "gain": c.gain.unwrap_or(1.0), "pan": c.pan.unwrap_or(0.0), "pitch": c.pitch.unwrap_or(0.0).round() as i32,
                "stretch": stretch, "fade_in": c.fade_in.unwrap_or(0.0), "fade_out": c.fade_out.unwrap_or(0.0),
                "muted": project.tracks.get(c.track).is_some_and(|t| t.mute)})
        })
        .collect();
    let patterns: Vec<Value> = project
        .patterns
        .iter()
        .chain(unrolled.iter().map(|(_, p)| p))
        .map(|p| {
            let notes: Vec<Value> = p
                .notes
                .iter()
                .flat_map(|(channel, list)| {
                    list.iter().map(move |n| {
                        json!({"channel": channel, "pitch": midi(n.pitch), "start": n.start,
                            "len": n.len, "vel": n.vel})
                    })
                })
                .collect();
            json!({"id": p.id, "bars": p.bars, "notes": notes})
        })
        .collect();
    snap["clips"] = json!(clips);
    snap["patterns"] = json!(patterns);
    drop_frozen_notes(project, &mut snap);
    snap
}

/// Strips whose frozen audio plays (Song mode only), and their channels.
fn frozen_sets(project: &Project) -> (Vec<u32>, Vec<String>) {
    let strips: Vec<u32> = project
        .strips
        .iter()
        .filter(|s| s.id != 0 && s.extra.get("frozen").is_some_and(|f| f.is_object()))
        .map(|s| s.id)
        .collect();
    let channels = project
        .channels
        .iter()
        .filter(|c| strips.contains(&c.mixer))
        .map(|c| c.id.clone())
        .collect();
    (strips, channels)
}

fn apply_freezes(project: &Project, snap: &mut Value) {
    let (strips, channels) = frozen_sets(project);
    if strips.is_empty() {
        return;
    }
    let frozen: Vec<Value> = project
        .strips
        .iter()
        .filter(|s| strips.contains(&s.id))
        .filter_map(|s| {
            let r = &s.extra["frozen"]["media_ref"];
            let ext = crate::media::extension(
                r["name"].as_str().unwrap_or(""),
                r["mime"].as_str().unwrap_or(""),
            )
            .ok()?;
            Some(json!({"strip_id": s.id, "media_hash": r["hash"], "media_ext": ext}))
        })
        .collect();
    snap["frozen_strips"] = json!(frozen);
    if let Some(list) = snap["channels"].as_array_mut() {
        for c in list
            .iter_mut()
            .filter(|c| channels.iter().any(|id| c["id"] == id.as_str()))
        {
            c["inserts"] = json!([]);
            c["automation"] = json!([]);
        }
    }
    if let Some(list) = snap["mixer"]["strips"].as_array_mut() {
        for s in list
            .iter_mut()
            .filter(|s| strips.iter().any(|id| s["id"] == *id))
        {
            s["clap_plugin"] = Value::Null;
        }
    }
}

fn drop_frozen_notes(project: &Project, snap: &mut Value) {
    let (_, channels) = frozen_sets(project);
    if channels.is_empty() {
        return;
    }
    if let Some(patterns) = snap["patterns"].as_array_mut() {
        for p in patterns {
            if let Some(notes) = p["notes"].as_array_mut() {
                notes.retain(|n| !channels.iter().any(|id| n["channel"] == id.as_str()));
            }
        }
    }
}

/// The engine request for the playlist.
pub fn song_playback(project: &Project, start_step: u32) -> Result<PlaybackProject, String> {
    let mut snapshot =
        PlaybackProject::from_json(&song_snapshot_json(project, start_step).to_string())?;
    crate::media::attach(&mut snapshot)?;
    attach_samples(project, &mut snapshot.channels);
    snapshot.plugin_helper = crate::clap::helper_path();
    Ok(snapshot)
}

/// Gives `sample` channels their decoded audio. A channel whose file is
/// missing plays the pluck voice instead, as the web build does.
pub fn attach_samples(
    project: &Project,
    channels: &mut [openbeats_audio::sequencer::PlaybackChannel],
) {
    for ch in channels {
        let Some(model) = project.channels.iter().find(|c| c.id == ch.id) else {
            continue;
        };
        ch.sample = model
            .extra
            .get("sample")
            .and_then(|s| crate::media::sample_data(&s["media_ref"]));
        if ch.sample.is_none() && ch.preset == "sample" {
            ch.preset = "pluck".into();
        }
    }
}

/// One channel as the engine needs it, for auditions and live MIDI.
pub fn channel_playback(
    project: &Project,
    id: &str,
) -> Option<openbeats_audio::sequencer::PlaybackChannel> {
    let snap = pattern_snapshot_json(project, 0);
    let ch = snap["channels"]
        .as_array()?
        .iter()
        .find(|c| c["id"] == id)?
        .clone();
    let mut ch = [serde_json::from_value(ch).ok()?];
    attach_samples(project, &mut ch);
    let [ch] = ch;
    Some(ch)
}

/// The engine request for the current pattern.
pub fn pattern_playback(project: &Project, start_step: u32) -> Result<PlaybackProject, String> {
    let mut snapshot =
        PlaybackProject::from_json(&pattern_snapshot_json(project, start_step).to_string())?;
    attach_samples(project, &mut snapshot.channels);
    snapshot.plugin_helper = crate::clap::helper_path();
    Ok(snapshot)
}
