//! The sequencer, per-strip voices, insert chains and mixer runtime, kept
//! together so the live CPAL callback and the offline freeze render run the
//! same code.
//!
//! Playlist audio clips, the metronome click, the test tone, the startup chime
//! and the master chain stay in `engine.rs`. This graph renders voices, strips
//! and mixer routing only.

use crate::automation::AutomationLane;
use crate::freeze::{frozen_frame, FrozenStrip};
use crate::mixer_runtime::MixerRuntime;
use crate::plugin::PluginProcessor;
use crate::sequencer::{PlaybackProject, Sequencer, Trigger};
use crate::strip::{gain_at, StripProcessor};
use crate::synth::VoicePool;

pub struct ProjectGraph {
    sample_rate: f32,
    sequencer: Sequencer,
    strip_pools: Vec<VoicePool>,
    strip_processors: Vec<StripProcessor>,
    strip_automation: Vec<Vec<AutomationLane>>,
    strip_frames: Vec<(f32, f32)>,
    frozen_channels: Vec<bool>,
    frozen_strips: Vec<FrozenStrip>,
    mixer_runtime: Option<MixerRuntime>,
}

impl ProjectGraph {
    /// Builds the graph for one playback pass. Called on the command thread, so
    /// allocation here is fine; `next_frame` must stay allocation-free.
    pub fn new(
        project: PlaybackProject,
        sample_rate: f32,
        plugin_inserts: Vec<(usize, PluginProcessor)>,
    ) -> Self {
        let frozen_channels: Vec<bool> = project
            .channels
            .iter()
            .map(|channel| {
                project
                    .frozen_strips
                    .iter()
                    .any(|frozen| frozen.strip_id == channel.mixer)
            })
            .collect();
        let strip_pools = project
            .channels
            .iter()
            .map(|_| VoicePool::new(sample_rate, 64))
            .collect();
        let strip_processors = project
            .channels
            .iter()
            .zip(&frozen_channels)
            .map(|(channel, frozen)| {
                if *frozen {
                    StripProcessor::new(sample_rate, &[])
                } else {
                    StripProcessor::new(sample_rate, &channel.inserts)
                }
            })
            .collect();
        let strip_automation = project
            .channels
            .iter()
            .map(|channel| channel.automation.clone())
            .collect();
        let strip_frames = vec![(0.0, 0.0); project.channels.len()];
        let channel_mixers: Vec<usize> = project.channels.iter().map(|ch| ch.mixer).collect();
        let mut mixer_runtime =
            MixerRuntime::new_with_plugins(&project.mixer, &channel_mixers, plugin_inserts);
        if let Some(runtime) = mixer_runtime.as_mut() {
            runtime.set_sample_rate(sample_rate);
        }
        let frozen_strips = project.frozen_strips.clone();
        let sequencer = Sequencer::new(project, sample_rate);
        Self {
            sample_rate,
            sequencer,
            strip_pools,
            strip_processors,
            strip_automation,
            strip_frames,
            frozen_channels,
            frozen_strips,
            mixer_runtime,
        }
    }

    /// Renders one stereo frame: tick the sequencer, trigger voices, process
    /// each channel strip and mix. `fallback` carries audition notes when the
    /// project has no channel strips.
    pub fn next_frame(
        &mut self,
        triggers: &mut Vec<Trigger>,
        fallback: &mut VoicePool,
    ) -> (f32, f32) {
        let Self {
            sample_rate,
            sequencer,
            strip_pools,
            strip_processors,
            strip_automation,
            strip_frames,
            frozen_channels,
            frozen_strips,
            mixer_runtime,
            ..
        } = self;

        sequencer.tick_into(triggers);
        for trigger in triggers.iter() {
            if frozen_channels
                .get(trigger.channel_index)
                .copied()
                .unwrap_or(false)
            {
                continue;
            }
            if let Some(channel) = sequencer.project().channels.get(trigger.channel_index) {
                if let Some(pool) = strip_pools.get_mut(trigger.channel_index) {
                    pool.trigger_panned(
                        channel,
                        trigger.pitch,
                        trigger.velocity,
                        trigger.duration_sec,
                        trigger.gain,
                        trigger.pan,
                    );
                } else {
                    fallback.trigger_panned(
                        channel,
                        trigger.pitch,
                        trigger.velocity,
                        trigger.duration_sec,
                        trigger.gain,
                        trigger.pan,
                    );
                }
            }
        }

        if strip_pools.is_empty() && frozen_strips.is_empty() {
            return fallback.next_frame();
        }

        let time = sequencer.position_steps();
        strip_frames.resize(strip_pools.len(), (0.0, 0.0));
        for (index, pool) in strip_pools.iter_mut().enumerate() {
            let (left, right) = pool.next_frame();
            let gain = strip_automation
                .get(index)
                .map(|lanes| gain_at(lanes, time))
                .unwrap_or(1.0);
            strip_frames[index] = match strip_processors.get_mut(index) {
                Some(processor) => processor.process(left * gain, right * gain),
                None => (left * gain, right * gain),
            };
        }
        if let Some(mixer) = mixer_runtime.as_mut() {
            if !frozen_strips.is_empty() {
                let position = sequencer.position_steps();
                let bpm = sequencer.project().bpm;
                for frozen in frozen_strips.iter() {
                    if let Some(index) = mixer.strip_index(frozen.strip_id) {
                        mixer.add_input(index, frozen_frame(frozen, position, bpm, *sample_rate));
                    }
                }
            }
            mixer.set_time(time);
            mixer.process(strip_frames)
        } else {
            strip_frames
                .iter()
                .fold((0.0, 0.0), |(left, right), (strip_left, strip_right)| {
                    (left + strip_left, right + strip_right)
                })
        }
    }

    pub fn sequencer(&self) -> &Sequencer {
        &self.sequencer
    }

    pub fn sequencer_mut(&mut self) -> &mut Sequencer {
        &mut self.sequencer
    }

    pub fn mixer(&self) -> Option<&MixerRuntime> {
        self.mixer_runtime.as_ref()
    }

    pub fn mixer_mut(&mut self) -> Option<&mut MixerRuntime> {
        self.mixer_runtime.as_mut()
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Voices active across every channel strip.
    pub fn active_voices(&self) -> usize {
        self.strip_pools.iter().map(VoicePool::active_voices).sum()
    }

    #[cfg(test)]
    pub(crate) fn channel_voice_count_for_test(&self, index: usize) -> usize {
        self.strip_pools
            .get(index)
            .map(VoicePool::active_voices)
            .unwrap_or(0)
    }

    /// Silences every strip voice and stops the transport without rebuilding.
    pub fn stop(&mut self) {
        self.sequencer.stop();
        for pool in &mut self.strip_pools {
            pool.all_notes_off();
        }
    }

    /// Moves the playhead without restarting the stream.
    pub fn seek(&mut self, step: u32) {
        for pool in &mut self.strip_pools {
            pool.all_notes_off();
        }
        self.sequencer.seek(step);
    }
}

/// Starts every strip's CLAP insert for `project` (live playback and offline
/// renders alike).
pub fn prepare_plugin_inserts(
    project: &PlaybackProject,
    sample_rate: f32,
) -> Result<Vec<(usize, crate::plugin::PluginProcessor)>, String> {
    let mut inserts = Vec::new();
    for strip in &project.mixer.strips {
        if let Some(plugin) = &strip.clap_plugin {
            let helper = project.plugin_helper.as_deref().ok_or_else(|| {
                format!(
                    "cannot load CLAP plugin '{}' because the Linux helper is unavailable",
                    plugin.name
                )
            })?;
            let processor = crate::plugin::PluginProcessor::launch(
                helper,
                &plugin.id,
                sample_rate,
                crate::plugin::DEFAULT_PLUGIN_QUANTUM,
                plugin.state.clone(),
            )?;
            for (&parameter_id, &value) in &plugin.parameters {
                processor.set_parameter(parameter_id, value)?;
            }
            processor.flush_parameters()?;
            inserts.push((strip.id, processor));
        }
    }
    Ok(inserts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> PlaybackProject {
        PlaybackProject::from_json(
            r#"{
                "bpm": 120,
                "steps": 16,
                "channels": [
                    {"id": "c1", "preset": "kick", "mixer": 1, "root": 60,
                     "attack": 0.05, "decay": 0.2, "release": 0.2, "tone": 0.8},
                    {"id": "c2", "preset": "keys", "mixer": 2, "root": 64,
                     "attack": 0.05, "decay": 0.2, "release": 0.2, "tone": 0.6}
                ],
                "notes": [
                    {"channel": "c1", "pitch": 36, "start": 0, "len": 2, "vel": 1.0},
                    {"channel": "c2", "pitch": 60, "start": 0, "len": 4, "vel": 0.8},
                    {"channel": "c1", "pitch": 36, "start": 4, "len": 2, "vel": 0.9},
                    {"channel": "c2", "pitch": 64, "start": 4, "len": 4, "vel": 0.7}
                ],
                "mixer": {"strips": [
                    {"id": 0, "gain": 1.0},
                    {"id": 1, "gain": 0.7},
                    {"id": 2, "gain": 0.5}
                ]}
            }"#,
        )
        .unwrap()
    }

    /// The pre-refactor callback loop, kept only to prove the extraction is
    /// behaviour-preserving.
    #[allow(clippy::too_many_arguments)]
    fn reference_frame(
        sequencer: &mut Sequencer,
        strip_pools: &mut [VoicePool],
        strip_processors: &mut [StripProcessor],
        strip_automation: &[Vec<AutomationLane>],
        strip_frames: &mut Vec<(f32, f32)>,
        mixer: &mut Option<MixerRuntime>,
        fallback: &mut VoicePool,
        triggers: &mut Vec<Trigger>,
    ) -> (f32, f32) {
        sequencer.tick_into(triggers);
        for trigger in triggers.iter() {
            if let Some(channel) = sequencer.project().channels.get(trigger.channel_index) {
                if let Some(pool) = strip_pools.get_mut(trigger.channel_index) {
                    pool.trigger_panned(
                        channel,
                        trigger.pitch,
                        trigger.velocity,
                        trigger.duration_sec,
                        trigger.gain,
                        trigger.pan,
                    );
                } else {
                    fallback.trigger_panned(
                        channel,
                        trigger.pitch,
                        trigger.velocity,
                        trigger.duration_sec,
                        trigger.gain,
                        trigger.pan,
                    );
                }
            }
        }
        if strip_pools.is_empty() {
            return fallback.next_frame();
        }
        let time = sequencer.position_steps();
        strip_frames.resize(strip_pools.len(), (0.0, 0.0));
        for (index, pool) in strip_pools.iter_mut().enumerate() {
            let (left, right) = pool.next_frame();
            let gain = strip_automation
                .get(index)
                .map(|lanes| gain_at(lanes, time))
                .unwrap_or(1.0);
            strip_frames[index] = match strip_processors.get_mut(index) {
                Some(processor) => processor.process(left * gain, right * gain),
                None => (left * gain, right * gain),
            };
        }
        if let Some(runtime) = mixer.as_mut() {
            runtime.set_time(time);
            runtime.process(strip_frames)
        } else {
            strip_frames
                .iter()
                .fold((0.0, 0.0), |(left, right), (strip_left, strip_right)| {
                    (left + strip_left, right + strip_right)
                })
        }
    }

    #[test]
    fn project_graph_matches_previous_callback_output() {
        let source = project();
        let mut graph = ProjectGraph::new(source.clone(), 48_000.0, Vec::new());

        let mut sequencer = Sequencer::new(source.clone(), 48_000.0);
        let mut strip_pools: Vec<VoicePool> = source
            .channels
            .iter()
            .map(|_| VoicePool::new(48_000.0, 64))
            .collect();
        let mut strip_processors: Vec<StripProcessor> = source
            .channels
            .iter()
            .map(|channel| StripProcessor::new(48_000.0, &channel.inserts))
            .collect();
        let strip_automation: Vec<Vec<AutomationLane>> = source
            .channels
            .iter()
            .map(|channel| channel.automation.clone())
            .collect();
        let mut strip_frames = vec![(0.0, 0.0); source.channels.len()];
        let channel_mixers: Vec<usize> = source.channels.iter().map(|c| c.mixer).collect();
        let mut mixer = MixerRuntime::new_with_plugins(&source.mixer, &channel_mixers, Vec::new());

        let mut graph_triggers = Vec::with_capacity(64);
        let mut reference_triggers = Vec::with_capacity(64);
        let mut graph_fallback = VoicePool::new(48_000.0, 8);
        let mut reference_fallback = VoicePool::new(48_000.0, 8);

        for frame in 0..48_000 {
            let graph_out = graph.next_frame(&mut graph_triggers, &mut graph_fallback);
            let reference_out = reference_frame(
                &mut sequencer,
                &mut strip_pools,
                &mut strip_processors,
                &strip_automation,
                &mut strip_frames,
                &mut mixer,
                &mut reference_fallback,
                &mut reference_triggers,
            );
            assert_eq!(graph_out, reference_out, "output diverged at frame {frame}");
        }
    }

    #[test]
    fn a_zero_channel_project_uses_the_fallback_pool() {
        let source = PlaybackProject::from_json(
            r#"{"bpm": 120, "steps": 4, "channels": [], "notes": [],
                "mixer": {"strips": [{"id": 0, "gain": 1.0}]}}"#,
        )
        .unwrap();
        let mut graph = ProjectGraph::new(source, 48_000.0, Vec::new());
        let mut fallback = VoicePool::new(48_000.0, 4);
        let mut triggers = Vec::new();
        assert_eq!(graph.next_frame(&mut triggers, &mut fallback), (0.0, 0.0));
    }
}
