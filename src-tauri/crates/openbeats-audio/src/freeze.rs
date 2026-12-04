//! Native strip freeze: render a strip's post-insert, pre-fader signal offline,
//! then play that audio back in place of the strip's channels and inserts.
//!
//! The render and playback both use [`ProjectGraph`], so a freeze sounds like
//! the engine that made it.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::project_graph::ProjectGraph;
use crate::sequencer::PlaybackProject;
use crate::synth::VoicePool;

/// Rendered audio for one frozen strip. The PCM is attached before playback,
/// keyed by the media cache's hash and extension.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct FrozenStrip {
    pub strip_id: usize,
    pub media_hash: String,
    pub media_ext: String,
    #[serde(skip)]
    pub samples: Arc<Vec<f32>>,
    #[serde(skip)]
    pub sample_rate: u32,
    #[serde(skip)]
    pub channels: u16,
}

/// One stereo frame of a frozen strip at a song position in 16th steps.
///
/// Frame 0 is song step 0. Linear interpolation resamples the frozen file to
/// the output rate; outside the file the strip is silent.
pub fn frozen_frame(
    strip: &FrozenStrip,
    position_steps: f32,
    bpm: f32,
    out_rate: f32,
) -> (f32, f32) {
    if !position_steps.is_finite()
        || !bpm.is_finite()
        || bpm <= 0.0
        || !out_rate.is_finite()
        || out_rate <= 0.0
        || strip.sample_rate == 0
        || strip.channels == 0
    {
        return (0.0, 0.0);
    }
    let channels = strip.channels as usize;
    let frames = strip.samples.len() / channels;
    if frames == 0 {
        return (0.0, 0.0);
    }
    let seconds = position_steps * 15.0 / bpm;
    // The sequencer advances before rendering a frame, so the render's first
    // sample is one output frame after step 0. Line the file up with that.
    let mut source = (seconds * strip.sample_rate as f32 - 1.0).max(0.0);
    // Position steps are f32, so a frame boundary can land a hair off an
    // integer. Snap near-integer reads to the exact sample; the error is far
    // below one sample and avoids interpolating between identical-rate frames.
    let nearest = source.round();
    if (source - nearest).abs() < 0.01 {
        source = nearest;
    }
    if source >= frames as f32 {
        return (0.0, 0.0);
    }
    let index = source.floor() as usize;
    let fraction = source.fract();
    let next = (index + 1).min(frames - 1);
    let sample =
        |frame: usize, channel: usize| strip.samples[frame * channels + channel.min(channels - 1)];
    let left = sample(index, 0) + (sample(next, 0) - sample(index, 0)) * fraction;
    let right = if channels == 1 {
        left
    } else {
        sample(index, 1) + (sample(next, 1) - sample(index, 1)) * fraction
    };
    (left, right)
}

/// Renders `project` offline and returns the strip's interleaved stereo
/// post-insert, pre-fader signal.
///
/// `project` must already be isolated (only this strip's channels audible, the
/// strip at unity with no sends or automation); `freezeRenderProject` in the UI
/// builds that copy. The tail covers the strip's insert decay.
pub fn render_strip_pre_fader(
    project: PlaybackProject,
    strip_id: usize,
    sample_rate: f32,
    tail_seconds: f32,
) -> Result<Vec<f32>, String> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err("freeze sample rate must be positive".into());
    }
    let strip = project
        .mixer
        .strips
        .iter()
        .find(|strip| strip.id == strip_id)
        .ok_or_else(|| format!("mixer strip {strip_id} does not exist"))?;
    if strip.clap_plugin.is_some() {
        return Err("a strip with a CLAP insert cannot be frozen by the native engine".into());
    }

    let seconds =
        project.steps as f32 / project.steps_per_second().max(0.001) + tail_seconds.max(0.0);
    let frames = (seconds * sample_rate).ceil().max(0.0) as usize;
    let mut graph = ProjectGraph::new(project, sample_rate, Vec::new());
    let index = graph
        .mixer()
        .and_then(|mixer| mixer.strip_index(strip_id))
        .ok_or_else(|| format!("mixer strip {strip_id} is not in the mixer graph"))?;

    let mut triggers = Vec::with_capacity(64);
    let mut fallback = VoicePool::new(sample_rate, 8);
    let mut output = Vec::with_capacity(frames * 2);
    for _ in 0..frames {
        graph.next_frame(&mut triggers, &mut fallback);
        let (left, right) = graph
            .mixer()
            .map(|mixer| mixer.pre_fader(index))
            .unwrap_or((0.0, 0.0));
        output.push(left);
        output.push(right);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two channels on strip 1 with an EQ and compressor, one on strip 2,
    /// strip 1 sending to strip 3.
    fn live_project() -> PlaybackProject {
        PlaybackProject::from_json(
            r#"{
                "bpm": 120,
                "steps": 16,
                "channels": [
                    {"id": "c1", "preset": "keys", "mixer": 1, "root": 60,
                     "attack": 0.01, "decay": 0.2, "release": 0.1, "tone": 0.7,
                     "inserts": [{"kind": "eq3", "low_db": 1.0, "mid_db": -2.0,
                                  "high_db": 1.5, "mid_hz": 900.0}]},
                    {"id": "c2", "preset": "bass", "mixer": 1, "root": 40,
                     "attack": 0.01, "decay": 0.3, "release": 0.1, "tone": 0.5,
                     "inserts": [{"kind": "compressor", "threshold_db": -18.0,
                                  "ratio": 3.0, "attack": 0.005, "release": 0.1,
                                  "knee_db": 6.0, "makeup_db": 1.0}]},
                    {"id": "c3", "preset": "lead", "mixer": 2, "root": 72,
                     "attack": 0.01, "decay": 0.2, "release": 0.1, "tone": 0.6}
                ],
                "notes": [
                    {"channel": "c1", "pitch": 60, "start": 0, "len": 4, "vel": 0.9},
                    {"channel": "c2", "pitch": 40, "start": 2, "len": 4, "vel": 0.8},
                    {"channel": "c3", "pitch": 72, "start": 0, "len": 2, "vel": 0.7},
                    {"channel": "c1", "pitch": 64, "start": 8, "len": 4, "vel": 0.8},
                    {"channel": "c2", "pitch": 43, "start": 10, "len": 4, "vel": 0.8}
                ],
                "mixer": {"strips": [
                    {"id": 0, "gain": 1.0},
                    {"id": 1, "gain": 0.8, "sends": [{"to": 3, "amount": 0.25}]},
                    {"id": 2, "gain": 0.7},
                    {"id": 3, "gain": 0.6}
                ]}
            }"#,
        )
        .unwrap()
    }

    /// The isolated project the UI sends to the freeze renderer.
    fn render_project(source: &PlaybackProject) -> PlaybackProject {
        let mut copy = source.clone();
        copy.loop_enabled = false;
        for channel in &mut copy.channels {
            channel.mute = channel.mixer != 1 || channel.mute;
            channel.solo = false;
        }
        for strip in &mut copy.mixer.strips {
            if strip.id == 1 {
                strip.gain = 1.0;
                strip.mute = false;
                strip.solo = false;
                strip.route = None;
                strip.sends.clear();
            } else {
                strip.solo = false;
            }
        }
        copy
    }

    fn render() -> Vec<f32> {
        render_strip_pre_fader(render_project(&live_project()), 1, 48_000.0, 1.0).unwrap()
    }

    #[test]
    fn frozen_playback_matches_live() {
        let live = live_project();
        let samples = render();
        let frozen = FrozenStrip {
            strip_id: 1,
            media_hash: "a".repeat(64),
            media_ext: "wav".into(),
            samples: Arc::new(samples),
            sample_rate: 48_000,
            channels: 2,
        };
        let mut frozen_project = live.clone();
        frozen_project.frozen_strips = vec![frozen];

        let mut live_graph = ProjectGraph::new(live, 48_000.0, Vec::new());
        let mut frozen_graph = ProjectGraph::new(frozen_project, 48_000.0, Vec::new());
        let mut live_triggers = Vec::with_capacity(64);
        let mut frozen_triggers = Vec::with_capacity(64);
        let mut live_fallback = VoicePool::new(48_000.0, 8);
        let mut frozen_fallback = VoicePool::new(48_000.0, 8);

        for frame in 0..96_000 {
            let live_out = live_graph.next_frame(&mut live_triggers, &mut live_fallback);
            let frozen_out = frozen_graph.next_frame(&mut frozen_triggers, &mut frozen_fallback);
            assert!(
                (live_out.0 - frozen_out.0).abs() <= 1e-5
                    && (live_out.1 - frozen_out.1).abs() <= 1e-5,
                "frozen output diverged at frame {frame}: live {live_out:?}, frozen {frozen_out:?}"
            );
        }
    }

    #[test]
    fn frozen_channels_trigger_no_voices() {
        let live = live_project();
        let frozen = FrozenStrip {
            strip_id: 1,
            media_hash: "a".repeat(64),
            media_ext: "wav".into(),
            samples: Arc::new(render()),
            sample_rate: 48_000,
            channels: 2,
        };
        let mut project = live;
        project.frozen_strips = vec![frozen];
        let mut graph = ProjectGraph::new(project, 48_000.0, Vec::new());
        let mut triggers = Vec::with_capacity(64);
        let mut fallback = VoicePool::new(48_000.0, 8);
        for _ in 0..48_000 {
            graph.next_frame(&mut triggers, &mut fallback);
        }
        assert_eq!(graph.channel_voice_count_for_test(0), 0);
        assert_eq!(graph.channel_voice_count_for_test(1), 0);
        assert_eq!(graph.channel_voice_count_for_test(2), 0);
    }

    fn constant_project() -> PlaybackProject {
        PlaybackProject::from_json(
            r#"{
                "bpm": 120, "steps": 16,
                "channels": [{"id": "c1", "preset": "kick", "mixer": 1}],
                "notes": [],
                "mixer": {"strips": [
                    {"id": 0, "gain": 1.0},
                    {"id": 1, "gain": 1.0},
                    {"id": 2, "gain": 1.0}
                ]}
            }"#,
        )
        .unwrap()
    }

    fn constant_frozen(value: f32) -> FrozenStrip {
        FrozenStrip {
            strip_id: 1,
            media_hash: "a".repeat(64),
            media_ext: "wav".into(),
            samples: Arc::new(vec![value; 48_000 * 2 * 2]),
            sample_rate: 48_000,
            channels: 2,
        }
    }

    fn master_at(mut project: PlaybackProject, frame: usize) -> (f32, f32) {
        project.frozen_strips = vec![constant_frozen(0.25)];
        let mut graph = ProjectGraph::new(project, 48_000.0, Vec::new());
        let mut triggers = Vec::with_capacity(64);
        let mut fallback = VoicePool::new(48_000.0, 8);
        let mut output = (0.0, 0.0);
        for _ in 0..=frame {
            output = graph.next_frame(&mut triggers, &mut fallback);
        }
        output
    }

    #[test]
    fn frozen_strip_fader_and_sends_still_apply() {
        let unity = master_at(constant_project(), 200);
        assert!(
            (unity.0 - 0.25).abs() < 1e-6,
            "unexpected unity mix: {unity:?}"
        );

        let mut quiet = constant_project();
        quiet.mixer.strips[1].gain = 0.5;
        let quiet = master_at(quiet, 200);
        assert!(
            (quiet.0 - 0.125).abs() < 1e-6,
            "fader not applied: {quiet:?}"
        );

        let mut sent = constant_project();
        sent.mixer.strips[1]
            .sends
            .push(crate::mixer::Send::new(2, 0.5));
        let sent = master_at(sent, 200);
        assert!(
            (sent.0 - 0.375).abs() < 1e-6,
            "send to strip 3 not summed: {sent:?}"
        );
    }

    #[test]
    fn frozen_frame_resamples_and_silences_outside() {
        let strip = FrozenStrip {
            strip_id: 1,
            media_hash: String::new(),
            media_ext: "wav".into(),
            samples: Arc::new(vec![0.0, 0.0, 1.0, 1.0, 0.5, 0.5, 0.25, 0.25]),
            sample_rate: 4,
            channels: 2,
        };
        // 4 frames at 4 Hz are one second; at 120 BPM one second is 8 steps.
        // The render's first sample is one output frame after step 0.
        let (left, right) = frozen_frame(&strip, 3.0, 120.0, 48_000.0);
        assert!((left - 0.5).abs() < 1e-6);
        assert!((right - 0.5).abs() < 1e-6);
        assert_eq!(frozen_frame(&strip, 10.0, 120.0, 48_000.0), (0.0, 0.0));
        assert_eq!(frozen_frame(&strip, -1.0, 120.0, 48_000.0), (0.0, 0.0));
    }

    #[test]
    fn render_rejects_missing_strip_and_clap() {
        let live = live_project();
        assert!(render_strip_pre_fader(live.clone(), 99, 48_000.0, 1.0).is_err());

        let mut clap = live;
        clap.mixer.strips[1].clap_plugin = Some(crate::mixer::ClapPluginInsert {
            id: "example".into(),
            name: "Example".into(),
            vendor: "Example".into(),
            state: None,
            parameters: Default::default(),
        });
        assert!(render_strip_pre_fader(clap, 1, 48_000.0, 1.0).is_err());
    }
}
