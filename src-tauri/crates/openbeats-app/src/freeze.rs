//! Strip freeze: render a strip's post-insert, pre-fader signal once and play
//! that audio in Song mode instead of its live channels.

use crate::media::{self, Imported};
use crate::model::{Project, Strip};
use crate::playback::{attach_samples, song_snapshot_json};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const MAX_TAIL_SECONDS: f64 = 10.0;
const SAMPLE_RATE: f32 = 48_000.0;

/// Why a strip cannot be frozen, as the message shown to the user.
pub fn blocker(project: &Project, strip_id: u32) -> Option<&'static str> {
    if strip_id == 0 {
        return Some("The master strip cannot be frozen");
    }
    let Some(strip) = project.strips.iter().find(|s| s.id == strip_id) else {
        return Some("This strip has no channels to freeze");
    };
    let fed = project.strips.iter().any(|s| {
        s.id != strip_id
            && s.id != 0
            && (s.route == strip_id
                || s.sends
                    .iter()
                    .any(|x| x["to"].as_u64() == Some(strip_id as u64)))
    });
    if fed {
        return Some("This strip is fed by another strip, and v1 freezes channel strips only");
    }
    if !strip.clap_plugin.is_null() {
        return Some("A strip with a CLAP insert cannot be frozen yet");
    }
    if !project.channels.iter().any(|c| c.mixer == strip_id) {
        return Some("This strip has no channels to freeze");
    }
    None
}

/// Seconds of tail after the song so reverbs and delays ring out.
pub fn tail_seconds(strip: &Strip) -> f64 {
    let mut longest: f64 = 0.0;
    for fx in strip.effects.iter().filter(|f| !f.bypass) {
        let p = |k: &str, d: f64| fx.params.get(k).copied().unwrap_or(d);
        match fx.kind.as_str() {
            "reverb" => longest = longest.max(0.35 + p("size", 0.5) * 3.6),
            "delay" => {
                let seconds = 0.05 + p("time", 0.32) * 0.7;
                let feedback = p("feedback", 0.35).clamp(0.01, 0.999);
                longest = longest.max(seconds * (0.001f64.ln() / feedback.ln()).ceil());
            }
            _ => {}
        }
    }
    (1.0 + longest).min(MAX_TAIL_SECONDS)
}

/// The project a freeze renders: only the strip's channels sound, and the
/// strip goes straight to master at unity with no sends or automation.
pub fn render_project(project: &Project, strip_id: u32) -> Project {
    let mut copy = project.clone();
    for c in &mut copy.channels {
        c.mute = c.mixer != strip_id || c.mute;
        c.solo = false;
    }
    for s in &mut copy.strips {
        s.solo = false;
        if s.id == strip_id {
            s.gain = 1.0;
            s.pan = 0.0;
            s.mute = false;
            s.route = 0;
            s.sends.clear();
            for lane in &mut s.automation {
                lane.points.clear();
            }
            s.extra.remove("frozen");
        }
    }
    copy.loop_enabled = false;
    copy
}

/// Everything the render depends on, hashed, to tell when a freeze is stale.
pub fn fingerprint(project: &Project, strip_id: u32) -> String {
    let channels: Vec<_> = project
        .channels
        .iter()
        .filter(|c| c.mixer == strip_id)
        .collect();
    let ids: Vec<&str> = channels.iter().map(|c| c.id.as_str()).collect();
    let notes: Vec<Value> = project
        .patterns
        .iter()
        .map(|p| {
            json!([
                p.id,
                p.bars,
                p.notes
                    .iter()
                    .filter(|(id, _)| ids.contains(&id.as_str()))
                    .collect::<Vec<_>>()
            ])
        })
        .collect();
    let strip = project.strips.iter().find(|s| s.id == strip_id);
    let key = json!({
        "bpm": project.bpm, "swing": project.swing,
        "channels": channels.iter().map(|c| json!([c.id, c.preset, c.gain, c.pan, c.mute, c.root, c.tone,
            c.attack, c.decay, c.release, c.step_len, c.transpose, c.extra.get("sample")])).collect::<Vec<_>>(),
        "notes": notes, "clips": project.clips, "tracks": project.tracks,
        "effects": strip.map(|s| &s.effects),
    });
    format!("{:x}", Sha256::digest(key.to_string().as_bytes()))[..16].to_string()
}

/// Renders the strip and caches the result as a float WAV.
pub fn render(project: &Project, strip_id: u32) -> Result<Imported, String> {
    if let Some(why) = blocker(project, strip_id) {
        return Err(why.into());
    }
    let strip = project
        .strips
        .iter()
        .find(|s| s.id == strip_id)
        .expect("checked by blocker");
    let isolated = render_project(project, strip_id);
    let mut json = song_snapshot_json(&isolated, 0);
    json["metronome"] = false.into();
    let mut snapshot = openbeats_audio::sequencer::PlaybackProject::from_json(&json.to_string())?;
    media::attach(&mut snapshot)?;
    attach_samples(&isolated, &mut snapshot.channels);
    let pcm = openbeats_audio::render_strip_pre_fader(
        snapshot,
        strip_id as usize,
        SAMPLE_RATE,
        tail_seconds(strip) as f32,
    )?;
    let wav = openbeats_audio::export::wav_f32_bytes(&pcm, SAMPLE_RATE as u32, 2);
    let name = if strip.name.trim().is_empty() {
        format!("Insert {strip_id}")
    } else {
        strip.name.trim().to_string()
    };
    media::import_bytes(&format!("{name} (frozen).wav"), wav)
}

impl Project {
    pub fn frozen(&self, strip_id: u32) -> Option<&Value> {
        self.strips
            .iter()
            .find(|s| s.id == strip_id)?
            .extra
            .get("frozen")
            .filter(|v| v.is_object())
    }

    pub fn set_frozen(&mut self, strip_id: u32, rendered: &Imported, fingerprint: String) {
        if let Some(s) = self.strips.iter_mut().find(|s| s.id == strip_id) {
            s.extra.insert(
                "frozen".into(),
                json!({
                    "media_ref": rendered.media_ref, "sample_id": crate::model::uid("frz"),
                    "engine": "native", "fingerprint": fingerprint,
                    "frozen_at": crate::snapshots::now_ms(),
                }),
            );
        }
    }

    pub fn unfreeze(&mut self, strip_id: u32) {
        if let Some(s) = self.strips.iter_mut().find(|s| s.id == strip_id) {
            s.extra.remove("frozen");
        }
    }

    /// Puts the frozen audio on a new Playlist track and unfreezes the strip.
    pub fn freeze_to_audio(&mut self, strip_id: u32) -> Result<(), String> {
        let frozen = self.frozen(strip_id).ok_or("this strip is not frozen")?;
        let r = frozen["media_ref"].clone();
        let name = r["name"].as_str().unwrap_or("frozen.wav").to_string();
        let ext = media::extension(&name, r["mime"].as_str().unwrap_or(""))?;
        let d = media::decoded(r["hash"].as_str().unwrap_or_default(), &ext)?;
        let seconds =
            d.samples.len() as f64 / d.channels.max(1) as f64 / d.sample_rate.max(1) as f64;
        let track = self.tracks.len();
        self.add_audio_clip(
            &Imported {
                media_ref: r,
                seconds,
                name,
            },
            track,
            0.0,
        );
        self.unfreeze(strip_id);
        Ok(())
    }
}
