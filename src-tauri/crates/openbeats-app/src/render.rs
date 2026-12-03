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
    let steps = snapshot.steps as f32;
    let steps_per_second = snapshot.bpm.max(1.0) * 4.0 / 60.0;
    let sr = SAMPLE_RATE as f32;
    let frames = ((steps / steps_per_second + TAIL_SECONDS) * sr).ceil() as usize;
    let master_gain = snapshot.master_gain;
    let mut graph = ProjectGraph::new(snapshot, sr, Vec::new());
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
        if i % 48_000 == 0 && !progress(i as f32 / frames as f32) {
            return Err("the export was cancelled".into());
        }
    }
    progress(1.0);
    Ok(out)
}

/// Encodes rendered audio for a file whose extension picks the format
/// (`.wav` 16-bit, `.flac`).
pub fn encode_for_path(samples: &[f32], path: &std::path::Path) -> Result<Vec<u8>, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("wav")
        .to_ascii_lowercase();
    let format = match ext.as_str() {
        "wav" => openbeats_audio::ExportFormat::Wav16,
        "flac" => openbeats_audio::ExportFormat::Flac,
        other => return Err(format!("cannot export .{other} yet; use .wav or .flac")),
    };
    openbeats_audio::encode_export(format, samples, SAMPLE_RATE, 2, 5)
}

/// Peak absolute sample, for a quick "did anything render" check.
pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}
