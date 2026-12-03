//! Reference track: a finished song to A/B against the mix, in step with the
//! transport and optionally at the mix's loudness.

use crate::analyzer::{integrated_loudness, split};
use crate::media::{self, Imported};
use crate::model::Project;
use crate::playback::song_snapshot_json;
use crate::render::{render, Range, SAMPLE_RATE};
use openbeats_audio::sequencer::PlaybackProject;
use serde_json::json;
use std::path::Path;

/// Largest boost or cut loudness matching applies, in dB.
pub const MAX_MATCH_DB: f64 = 24.0;

#[derive(Clone, Debug)]
pub struct Reference {
    pub file: Imported,
    /// Integrated loudness; `None` when silent.
    pub lufs: Option<f64>,
}

fn finite(v: f64) -> Option<f64> {
    v.is_finite().then_some(v)
}

pub fn load(path: &Path) -> Result<Reference, String> {
    let file = media::import(path)?;
    let hash = file.media_ref["hash"].as_str().unwrap_or_default();
    let ext = media::extension(&file.name, "")?;
    let d = media::decoded(hash, &ext)?;
    let lufs = match d.channels {
        1 => integrated_loudness(&d.samples, &d.samples, d.sample_rate as f32),
        _ => {
            let stereo: Vec<f32> = d
                .samples
                .chunks(d.channels as usize)
                .flat_map(|f| [f[0], f[1]])
                .collect();
            let (l, r) = split(&stereo);
            integrated_loudness(&l, &r, d.sample_rate as f32)
        }
    };
    Ok(Reference {
        file,
        lufs: finite(lufs),
    })
}

/// Integrated loudness of the rendered song; `None` when silent.
pub fn mix_lufs(project: &Project) -> Result<Option<f64>, String> {
    let pcm = render(project, Range::Song, |_| true)?;
    let (l, r) = split(&pcm);
    Ok(finite(integrated_loudness(&l, &r, SAMPLE_RATE as f32)))
}

/// Gain that brings the reference to the mix's loudness (1 when unknown).
pub fn match_gain(reference: Option<f64>, mix: Option<f64>) -> f64 {
    match (reference, mix) {
        (Some(r), Some(m)) => 10f64.powf((m - r).clamp(-MAX_MATCH_DB, MAX_MATCH_DB) / 20.0),
        _ => 1.0,
    }
}

pub fn gain_db(gain: f64) -> String {
    let db = 20.0 * gain.log10();
    if db.abs() < 0.05 {
        "0.0 dB".into()
    } else {
        format!("{}{db:.1} dB", if db > 0.0 { "+" } else { "" })
    }
}

/// The engine request while B is selected: the song's timeline with every
/// voice muted and only the reference sounding, untouched by mixer effects.
pub fn playback(
    project: &Project,
    reference: &Reference,
    gain: f64,
    start_step: u32,
) -> Result<PlaybackProject, String> {
    let mut snap = song_snapshot_json(project, start_step);
    let ticks_per_second = project.bpm.max(1.0) * 480.0 / 60.0;
    let length = (reference.file.seconds * ticks_per_second).ceil() as u64;
    let steps = (length / 120 + 1) as u32;
    let r = &reference.file.media_ref;
    snap["audio_clips"] = json!([{
        "id": "reference", "media_hash": r["hash"],
        "media_ext": media::extension(&reference.file.name, "")?,
        "start_tick": 0, "length_ticks": length, "source_offset_ticks": 0,
        "gain": gain, "pan": 0.0, "fade_in": 0, "fade_out": 0,
        "loop_mode": "off", "reversed": false, "normalized": false, "muted": false,
    }]);
    if let Some(channels) = snap["channels"].as_array_mut() {
        for c in channels {
            c["mute"] = true.into();
            c["inserts"] = json!([]);
        }
    }
    if let Some(strips) = snap["mixer"]["strips"].as_array_mut() {
        for s in strips {
            s["inserts"] = json!([]);
        }
    }
    snap["master_gain"] = 1.0.into();
    snap["metronome"] = false.into();
    snap["clips"] = json!([]);
    snap["frozen_strips"] = json!([]);
    let total = snap["steps"].as_u64().unwrap_or(0) as u32;
    snap["steps"] = total.max(steps).into();
    let mut out = PlaybackProject::from_json(&snap.to_string())?;
    media::attach(&mut out)?;
    Ok(out)
}
