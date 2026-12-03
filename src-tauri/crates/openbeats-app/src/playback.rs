//! Project → engine snapshot, ported from `buildPlaybackSnapshot` in
//! `src/lib/nativeAudio.ts` (pattern mode). The output is the same JSON the
//! Tauri shell sends to `start_playback`, so both front ends drive the engine
//! identically; `tests/playback.rs` checks it against the TypeScript output.
//!
//! Not yet ported: song mode (playlist clips and audio clips) and frozen
//! strips. Frozen strips play live until the freeze port lands.

use crate::model::{Project, Strip};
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
    })
}

/// Snapshot of the current pattern looping from `start_step`, as JSON.
pub fn pattern_snapshot_json(project: &Project, start_step: u32) -> Value {
    let steps = project.pattern_steps(&project.current_pattern);
    let mut notes = Vec::new();
    if let Some(pattern) = project.current_pattern() {
        // Step order, then channel order, matching eventsAtPatternStep.
        for step in 0..steps {
            for channel in &project.channels {
                if !project.channel_audible(&channel.id) {
                    continue;
                }
                for n in pattern.notes.get(&channel.id).into_iter().flatten() {
                    let start = (n.start * 4.0).round() / 4.0;
                    if (start - step as f64).abs() < 0.001 {
                        notes.push(
                            json!({"channel": channel.id, "pitch": midi(n.pitch), "start": step,
                            "len": n.len, "vel": n.vel, "gain": 1, "pan": 0}),
                        );
                    }
                }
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

/// The engine request for the current pattern.
pub fn pattern_playback(project: &Project, start_step: u32) -> Result<PlaybackProject, String> {
    PlaybackProject::from_json(&pattern_snapshot_json(project, start_step).to_string())
}
