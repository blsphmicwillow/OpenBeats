//! Offline rendering for export: the same graph and master chain the live
//! engine runs (`engine.rs` `CallbackState`), driven as fast as the CPU allows.
//!
//! Not yet included: CLAP plugin inserts, playlist audio clips and frozen
//! strips (none of which the GPUI app edits yet).

use crate::model::Project;
use crate::playback::{pattern_snapshot_json, song_snapshot_json};
use openbeats_audio::dsp::{Compressor, Eq3, TruePeakLimiter};
use openbeats_audio::project_graph::ProjectGraph;
use openbeats_audio::sequencer::PlaybackProject;
use openbeats_audio::ExportFormat;
use openbeats_audio::VoicePool;

pub const SAMPLE_RATE: u32 = 48_000;
/// Silence kept after the last step so reverbs and releases finish.
pub const TAIL_SECONDS: f32 = 2.0;

/// The master processing of the live engine, same settings.
struct MasterChain {
    eq: [Eq3; 2],
    compressor: [Compressor; 2],
    limiter: TruePeakLimiter,
    gain: f32,
}

impl MasterChain {
    fn new(sample_rate: f32, gain: f32) -> Self {
        let mut eq = [Eq3::new(sample_rate); 2];
        for band in &mut eq {
            band.set_params(0.0, 0.0, 0.0, 1_000.0);
        }
        let mut compressor = [Compressor::new(sample_rate); 2];
        for comp in &mut compressor {
            comp.set_params(-14.0, 3.0, 0.1, 0.25, 6.0, 0.0);
        }
        let mut limiter = TruePeakLimiter::new(sample_rate);
        limiter.set_params(-1.0, 1.0, 80.0);
        Self {
            eq,
            compressor,
            limiter,
            gain: gain.clamp(0.0, 2.0),
        }
    }

    fn process(&mut self, left: f32, right: f32) -> (f32, f32) {
        let l = self.compressor[0].process(self.eq[0].process(left));
        let r = self.compressor[1].process(self.eq[1].process(right));
        let (l, r) = self.limiter.process(l, r);
        (
            (l * self.gain).clamp(-1.0, 1.0),
            (r * self.gain).clamp(-1.0, 1.0),
        )
    }
}

/// What to render: the current pattern once, or the whole song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Pattern,
    Song,
}

/// Renders the project to interleaved stereo f32 at `SAMPLE_RATE`, without
/// looping. `progress` is called with 0..1 now and then; return false to stop.
pub fn render(
    project: &Project,
    range: Range,
    progress: impl FnMut(f32) -> bool,
) -> Result<Vec<f32>, String> {
    render_at(project, range, SAMPLE_RATE, progress)
}

/// `render` at another sample rate (the export dialog offers 44.1 and 48 kHz).
pub fn render_at(
    project: &Project,
    range: Range,
    sample_rate: u32,
    mut progress: impl FnMut(f32) -> bool,
) -> Result<Vec<f32>, String> {
    let mut json = match range {
        Range::Pattern => pattern_snapshot_json(project, 0),
        Range::Song => song_snapshot_json(project, 0),
    };
    json["loop_enabled"] = false.into();
    json["metronome"] = false.into();
    let mut snapshot = PlaybackProject::from_json(&json.to_string())?;
    crate::media::attach(&mut snapshot)?;
    crate::playback::attach_samples(project, &mut snapshot.channels);
    let steps = snapshot.steps as f32;
    let steps_per_second = snapshot.bpm.max(1.0) * 4.0 / 60.0;
    let sr = sample_rate as f32;
    let frames = ((steps / steps_per_second + TAIL_SECONDS) * sr).ceil() as usize;
    let master_gain = snapshot.master_gain;
    // CLAP inserts render too; the mixer waits for each plugin's answer
    // because this loop runs faster than real time.
    snapshot.plugin_helper = crate::clap::helper_path();
    let plugins = if snapshot
        .mixer
        .strips
        .iter()
        .any(|s| s.clap_plugin.is_some())
    {
        openbeats_audio::project_graph::prepare_plugin_inserts(&snapshot, sr)?
    } else {
        Vec::new()
    };
    let mut graph = ProjectGraph::new(snapshot, sr, plugins);
    if let Some(mixer) = graph.mixer_mut() {
        mixer.set_offline(true);
    }
    let mut fallback = VoicePool::new(sr, 8);
    let mut triggers = Vec::with_capacity(64);
    let mut master = MasterChain::new(sr, master_gain);
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        // With looping off the sequencer finishes at the last step and the
        // voices ring out through the tail.
        let (l, r) = graph.next_frame(&mut triggers, &mut fallback);
        // Audio clips join after the mixer, as in the live engine's callback.
        let seq = graph.sequencer();
        let (al, ar) = openbeats_audio::audio_clips::render_audio_clips(
            &seq.project().audio_clips,
            seq.position_steps(),
            seq.project().bpm,
        );
        let (l, r) = master.process(l + al, r + ar);
        out.push(l);
        out.push(r);
        if i % sample_rate as usize == 0 && !progress(i as f32 / frames as f32) {
            return Err("the export was cancelled".into());
        }
    }
    if graph.mixer().is_some_and(|m| m.failed_plugins() > 0) {
        return Err("a CLAP plugin stopped during the export".into());
    }
    progress(1.0);
    Ok(out)
}

/// Encodes rendered audio for a file whose extension picks the format:
/// `.wav` (16-bit), `.flac` and `.mp3` natively, `.ogg` and `.m4a` via ffmpeg
/// (use `write_export` for those).
pub fn encode_for_path(samples: &[f32], path: &std::path::Path) -> Result<Vec<u8>, String> {
    let format = format_for(path)?;
    if format.needs_ffmpeg() {
        return Err(format!(
            "{} export needs ffmpeg; use write_export",
            format.label()
        ));
    }
    openbeats_audio::encode_export(format, samples, SAMPLE_RATE, 2, 7)
}

pub fn format_for(path: &std::path::Path) -> Result<ExportFormat, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("wav");
    ExportFormat::parse(ext)
        .ok_or_else(|| format!("cannot export .{ext}; use .wav, .flac, .mp3, .ogg or .m4a"))
}

/// Encodes and writes an export, running ffmpeg for OGG and M4A.
pub fn write_export(samples: &[f32], path: &std::path::Path) -> Result<(), String> {
    write_encoded(samples, SAMPLE_RATE, format_for(path)?, 7, path)
}

/// Writes `samples` (interleaved stereo at `sample_rate`) as `format`;
/// `quality` 1–10 picks the lossy bitrate as in the web export dialog.
pub fn write_encoded(
    samples: &[f32],
    sample_rate: u32,
    format: ExportFormat,
    quality: u8,
    path: &std::path::Path,
) -> Result<(), String> {
    if !format.needs_ffmpeg() {
        let bytes = openbeats_audio::encode_export(format, samples, sample_rate, 2, quality)?;
        return std::fs::write(path, bytes)
            .map_err(|e| format!("could not write {}: {e}", path.display()));
    }
    let temp = std::env::temp_dir().join(format!(
        "openbeats-export-{}-{}.wav",
        std::process::id(),
        samples.len()
    ));
    std::fs::write(
        &temp,
        openbeats_audio::export::wav_bytes(samples, sample_rate, 2, 16),
    )
    .map_err(|e| format!("could not stage the render: {e}"))?;
    let out = std::process::Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(&temp)
        .args(openbeats_audio::export::ffmpeg_args(format, quality))
        .arg(path)
        .output();
    std::fs::remove_file(&temp).ok();
    match out {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!(
            "ffmpeg could not encode the file: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(_) => Err(format!(
            "{} export needs ffmpeg on your PATH — install it, or export WAV or FLAC",
            format.label()
        )),
    }
}

/// One stem: a copy of the project that plays only one mixer strip's
/// channels (`stemProjects` in `src/model/stemExport.ts`).
pub struct Stem {
    pub name: String,
    pub project: Project,
}

pub fn stems(source: &Project) -> Vec<Stem> {
    let base = |keep: Option<u32>| {
        let mut p = source.clone();
        for c in &mut p.channels {
            c.solo = false;
            c.mute = c.mute || Some(c.mixer) != keep;
        }
        for s in &mut p.strips {
            s.solo = false;
            if Some(s.id) == keep {
                s.mute = false;
            } else {
                s.extra.insert("frozen".into(), serde_json::Value::Null);
            }
            if s.id == 0 {
                s.effects.clear();
                s.clap_plugin = serde_json::Value::Null;
            }
        }
        p
    };
    let mut out = Vec::new();
    for strip in &source.strips {
        if !source.channels.iter().any(|c| c.mixer == strip.id) {
            continue;
        }
        let mut project = base(Some(strip.id));
        project.audio_clips.clear();
        let name = if !strip.name.is_empty() {
            strip.name.clone()
        } else if strip.id == 0 {
            "Master".into()
        } else {
            format!("Insert {}", strip.id)
        };
        out.push(Stem { name, project });
    }
    if !source.audio_clips.is_empty() {
        out.push(Stem {
            name: "Audio clips".into(),
            project: base(None),
        });
    }
    out
}

/// `stemFileName`: "01 Drums.wav".
pub fn stem_file_name(index: usize, name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let safe = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    format!(
        "{:02} {}.wav",
        index + 1,
        if safe.is_empty() { "Stem" } else { &safe }
    )
}

/// Peak absolute sample, for a quick "did anything render" check.
pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}
