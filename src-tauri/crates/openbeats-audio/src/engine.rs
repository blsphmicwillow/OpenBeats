//! CPAL device layer (feature = "device").
//!
//! The stream is created and owned by a dedicated thread, because `cpal::Stream`
//! is not `Send` on every backend. The UI talks to that thread over a channel
//! and reads meters from atomics, which keeps the Tauri state `Send + Sync`.
//!
//! Linux note: ALSA's `default` PCM is often a null sink when PipeWire owns the
//! hardware, which is why playback can look fine (the step counter moves) while
//! nothing is audible. The device picker in `crate::devices` prefers the
//! PipeWire/PulseAudio bridge on Linux and every stream failure is logged, so the
//! UI can show which device actually opened.
//!
//! Realtime notes: state is shared with the callback through a `Mutex` that the
//! callback only ever tries to lock, so a stalled command thread produces a
//! dropped buffer, never a blocked audio thread.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, SupportedBufferSize};

use crate::audio_clips::render_audio_clips;
use crate::devices::{self, AudioDevices, Candidate, DeviceInfo};
use crate::dsp::{Compressor, Eq3, Transmitter, TruePeakLimiter};
use crate::logger::AudioLogger;
use crate::plugin::{PluginControl, PluginProcessor, DEFAULT_PLUGIN_QUANTUM};
use crate::project_graph::ProjectGraph;
use crate::sequencer::{PlaybackChannel, PlaybackProject, Trigger};
use crate::synth::VoicePool;
use crate::DEFAULT_SAMPLE_RATE;

/// What the audio thread is told to do.
pub enum EngineCommand {
    Play {
        project: PlaybackProject,
        plugin_inserts: Vec<(usize, PluginProcessor)>,
    },
    Stop,
    SetMasterGain(f32),
    /// Level of the cue (headphone) bus on outputs 3/4.
    SetCueGain(f32),
    TestTone(f32),
    /// One synth note independent of the transport (instrument audition).
    PreviewNote {
        channel: PlaybackChannel,
        pitch: u8,
        velocity: f32,
        seconds: f32,
    },
    /// Releases held preview voices of one pitch (MIDI note-off).
    PreviewNoteOff(u8),
    /// A metronome click right now; `true` accents the first beat of the bar.
    Click(bool),
    /// Move the native transport without stopping the stream.
    Seek(u32),
    /// Startup chime: decoded samples plus their original sample rate.
    Chime(Vec<f32>, u32),
    /// Reopen the stream on a named device, or the system default when `None`.
    SwitchDevice(Option<String>),
    /// Reopen the stream with the device's smallest buffer, or the default one.
    SetLowLatency(bool),
    /// Apply an output and latency choice together, avoiding two stream rebuilds.
    Reconfigure {
        device: Option<String>,
        low_latency: bool,
    },
    Shutdown,
}

/// Where the current session's recovery ring buffer lives. The slot is stable so
/// a stream restart does not invalidate the handle the UI holds.
pub type LoggerSlot = Arc<Mutex<Option<Arc<Mutex<AudioLogger>>>>>;

#[derive(Debug)]
struct Shared {
    playing: AtomicU32,
    step: AtomicU32,
    meter_left: AtomicU32,
    meter_right: AtomicU32,
    /// Peak per mixer strip (id, level) since the UI last read them.
    strip_meters: Mutex<Vec<(u32, f32)>>,
    voices: AtomicU32,
    transient: AtomicU32,
    stream_errors: AtomicU32,
    sample_rate: AtomicU32,
    latency_ms: AtomicU32,
    channels: AtomicU32,
    /// How many times the stream was reopened (device switch or recovery).
    device_swaps: AtomicU32,
    /// Total callbacks, so a stream that silently stops calling back can be
    /// distinguished from a healthy but idle stream.
    callbacks: AtomicU32,
    /// Frames per callback the device actually asks for. The requested buffer
    /// and the granted one differ on PipeWire, so reporting only the request
    /// hides the case that matters.
    buffer_frames: AtomicU32,
    /// Nominal callback period for the current buffer, in microseconds.
    nominal_us: AtomicU32,
    /// Worst callback interval seen, in microseconds. A stream that runs but
    /// cannot keep up shows up here before it shows up as an audible glitch.
    interval_max_us: AtomicU32,
    /// Callbacks whose interval exceeded 1.5x nominal.
    deadline_misses: AtomicU32,
    /// Smoothed render time as a share of the callback period, in permille.
    dsp_load_pm: AtomicU32,
    /// Worst single-block render share since the last snapshot, in permille.
    dsp_peak_pm: AtomicU32,
    /// Sound-server node the stream is connected to, filled at open time.
    sink: Mutex<String>,
    /// CPAL host the stream was opened on.
    host: Mutex<String>,
    /// Raised by the callback when a diagnostic line is due; printed off-callback.
    log_tick: AtomicU32,
    /// Stall-triggered reopens since launch.
    stall_reopens: AtomicU32,
    /// The last stall reopen, with reason, buffers and silence.
    reopen_log: Mutex<String>,
    plugin_status: Mutex<Vec<(usize, Arc<AtomicU8>)>>,
    plugin_controls: Mutex<Vec<(usize, String, PluginControl)>>,
    /// Last cue gain survives a stream rebuild during playback.
    cue_gain: AtomicU32,
    /// The last stream or reopen failure, so the UI can explain silence that
    /// produced no error dialog. Cleared when a stream opens successfully.
    last_error: Mutex<String>,
    device: Mutex<String>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            playing: AtomicU32::new(0),
            step: AtomicU32::new(0),
            meter_left: AtomicU32::new(0),
            meter_right: AtomicU32::new(0),
            strip_meters: Mutex::new(Vec::with_capacity(64)),
            voices: AtomicU32::new(0),
            transient: AtomicU32::new(0),
            stream_errors: AtomicU32::new(0),
            sample_rate: AtomicU32::new(0),
            latency_ms: AtomicU32::new(0),
            channels: AtomicU32::new(0),
            device_swaps: AtomicU32::new(0),
            callbacks: AtomicU32::new(0),
            buffer_frames: AtomicU32::new(0),
            nominal_us: AtomicU32::new(0),
            interval_max_us: AtomicU32::new(0),
            deadline_misses: AtomicU32::new(0),
            dsp_load_pm: AtomicU32::new(0),
            dsp_peak_pm: AtomicU32::new(0),
            sink: Mutex::new(String::new()),
            host: Mutex::new(String::new()),
            log_tick: AtomicU32::new(0),
            stall_reopens: AtomicU32::new(0),
            reopen_log: Mutex::new(String::new()),
            plugin_status: Mutex::new(Vec::new()),
            plugin_controls: Mutex::new(Vec::new()),
            cue_gain: AtomicU32::new(1.0f32.to_bits()),
            last_error: Mutex::new(String::new()),
            device: Mutex::new(String::new()),
        }
    }
}

/// Records a failure the UI can show and the log keeps.
fn remember_error(shared: &Shared, message: impl Into<String>) {
    if let Ok(mut slot) = shared.last_error.lock() {
        *slot = message.into();
    }
}

/// Records a stall reopen: counted for the UI, and kept verbatim for Copy
/// diagnostics. Called from the command thread, never from the callback.
fn remember_reopen(shared: &Shared, line: &str) {
    shared.stall_reopens.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut slot) = shared.reopen_log.lock() {
        *slot = line.to_string();
    }
}

fn clear_error(shared: &Shared) {
    if let Ok(mut slot) = shared.last_error.lock() {
        slot.clear();
    }
}

use crate::watchdog::{give_up_message, is_stalled, reopen_line, StallAction, StallPolicy};

fn store_f32(slot: &AtomicU32, value: f32) {
    slot.store(value.to_bits(), Ordering::Relaxed);
}

fn load_f32(slot: &AtomicU32) -> f32 {
    f32::from_bits(slot.load(Ordering::Relaxed))
}

/// A snapshot for the UI: meters, transport position, device and stream health.
#[derive(Debug, Clone, serde::Serialize)]
pub struct EngineSnapshot {
    pub playing: bool,
    pub step: u32,
    pub meter_left: f32,
    pub meter_right: f32,
    /// Peak per mixer strip, `(strip id, level)`.
    pub strip_meters: Vec<(u32, f32)>,
    pub voices: u32,
    pub transient: f32,
    pub stream_errors: u32,
    pub sample_rate: f32,
    pub device: String,
    /// Estimated output latency in milliseconds for the current buffer.
    pub latency_ms: f32,
    /// Channels the open stream writes to (4 or more means cue is routed).
    pub channels: u32,
    pub device_swaps: u32,
    /// Total stream callbacks since launch. A stream that stops calling back
    /// stops counting, which is how "open but not running" is detected.
    pub callbacks: u32,
    /// Peak of the last rendered block, 0..1. Zero while callbacks still climb
    /// means the graph is silent rather than the device.
    pub peak: f32,
    /// The last stream or reopen failure, empty while the engine is healthy.
    pub last_error: String,
    /// Frames per callback the device actually grants.
    pub buffer_frames: u32,
    /// Worst callback interval in milliseconds since the stream opened.
    pub interval_max_ms: f32,
    /// Callbacks that arrived later than 1.5x their nominal period.
    pub deadline_misses: u32,
    /// Share of each callback period spent rendering, 0..1 (smoothed). Above
    /// 1 the engine cannot keep up and the output glitches.
    pub dsp_load: f32,
    /// Worst single block since the previous snapshot, same scale.
    pub dsp_peak: f32,
    /// Output peak in dBFS; -120 when the graph is silent.
    pub peak_db: f32,
    /// Linux sound-server node the stream is routed to, empty elsewhere.
    pub sink: String,
    /// CPAL host the stream was opened on.
    pub host: String,
    /// Stall-triggered reopens since launch.
    pub stall_reopens: u32,
    /// The last stall reopen, with its reason, buffers and silence.
    pub last_reopen: String,
    /// Mixer strip IDs whose supervised CLAP helper has stopped.
    pub failed_plugin_strips: Vec<usize>,
}

/// Render time as a share of the callback period, capped at 4 (a stalled
/// block should not freeze the meter at an absurd value).
fn dsp_share(render_us: f32, period_us: f32) -> f32 {
    if period_us <= 0.0 {
        return 0.0;
    }
    (render_us / period_us).clamp(0.0, 4.0)
}

/// One-pole smoothing: rises quickly, falls over roughly half a second at
/// typical buffer sizes, so the meter is readable without hiding spikes.
fn smooth_load(previous: f32, share: f32) -> f32 {
    let k = if share > previous { 0.3 } else { 0.05 };
    previous + (share - previous) * k
}

struct CallbackState {
    sample_rate: f32,
    graph: Option<ProjectGraph>,
    voice_pool: VoicePool,
    eq: [Eq3; 2],
    compressor: [Compressor; 2],
    limiter: TruePeakLimiter,
    transmitter: Transmitter,
    logger: Arc<Mutex<AudioLogger>>,
    master_gain: f32,
    cue_gain: f32,
    tone_seconds_left: f32,
    tone_phase: f32,
    click_left: f32,
    click_phase: f32,
    click_freq: f32,
    triggers: Vec<Trigger>,
    chime: Vec<f32>,
    chime_pos: f32,
    chime_step: f32,
    callbacks: u64,
    /// Timestamp of the previous callback and its nominal period, used to count
    /// deadline misses without allocating or locking.
    last_callback: Option<std::time::Instant>,
    /// Smoothed render share, see `EngineSnapshot::dsp_load`.
    dsp_load: f32,
    nominal_us: f32,
}

impl CallbackState {
    fn new(sample_rate: f32, logger: Arc<Mutex<AudioLogger>>) -> Self {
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
            sample_rate,
            graph: None,
            voice_pool: VoicePool::new(sample_rate, 64),
            eq,
            compressor,
            limiter,
            transmitter: Transmitter::new(sample_rate),
            logger,
            master_gain: 1.0,
            cue_gain: 1.0,
            tone_seconds_left: 0.0,
            tone_phase: 0.0,
            click_left: 0.0,
            click_phase: 0.0,
            click_freq: 1_000.0,
            triggers: Vec::with_capacity(64),
            chime: Vec::new(),
            chime_pos: 0.0,
            chime_step: 1.0,
            callbacks: 0,
            last_callback: None,
            dsp_load: 0.0,
            nominal_us: 0.0,
        }
    }

    /// Renders one stereo frame through the whole chain, plus the transmitter's
    /// transient reading for the UI.
    /// Starts a short click; accented clicks are higher and louder.
    fn trigger_click(&mut self, accent: bool) {
        self.click_left = 0.045;
        self.click_phase = 0.0;
        self.click_freq = if accent { 1_760.0 } else { 1_100.0 };
    }

    #[inline]
    fn next_frame(&mut self) -> (f32, f32, f32) {
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        let mut audio_clip_frame = (0.0, 0.0);

        // Disjoint field borrows so the graph can own the sequencer while the
        // fallback pool stays available for audition notes.
        let mut click = None;
        let Self {
            graph,
            voice_pool,
            triggers,
            ..
        } = self;
        let (voice_l, voice_r) = if let Some(graph) = graph.as_mut() {
            let output = graph.next_frame(triggers, voice_pool);
            let sequencer = graph.sequencer();
            if sequencer.project().metronome {
                if let Some(step) = sequencer.last_emitted_step() {
                    if step % 4 == 0 {
                        click = Some(step % 16 == 0);
                    }
                }
            }
            audio_clip_frame = render_audio_clips(
                &sequencer.project().audio_clips,
                sequencer.position_steps(),
                sequencer.project().bpm,
            );
            output
        } else {
            (0.0, 0.0)
        };
        if let Some(accent) = click {
            self.trigger_click(accent);
        }
        left += voice_l;
        right += voice_r;
        left += audio_clip_frame.0;
        right += audio_clip_frame.1;

        // Test tone, so "is the device alive" is answerable without a project.
        if self.tone_seconds_left > 0.0 {
            let dt = 440.0 / self.sample_rate;
            self.tone_phase = (self.tone_phase + dt).fract();
            let tone = (2.0 * std::f32::consts::PI * self.tone_phase).sin() * 0.2;
            left += tone;
            right += tone;
            self.tone_seconds_left -= 1.0 / self.sample_rate;
        }

        // Metronome click: a short sine burst on every quarter note.
        if self.click_left > 0.0 {
            let dt = self.click_freq / self.sample_rate.max(1.0);
            self.click_phase = (self.click_phase + dt).fract();
            let envelope = (self.click_left / 0.045).clamp(0.0, 1.0);
            let value =
                (2.0 * std::f32::consts::PI * self.click_phase).sin() * 0.3 * envelope * envelope;
            left += value;
            right += value;
            self.click_left -= 1.0 / self.sample_rate.max(1.0);
        }

        // Startup chime, resampled to the open device rate.
        let chime_len = self.chime.len() as f32;
        if chime_len > 0.0 && self.chime_pos < chime_len {
            let index = self.chime_pos as usize;
            let frac = self.chime_pos - index as f32;
            let next = self.chime.get(index + 1).copied().unwrap_or(0.0);
            let value = (self.chime[index] * (1.0 - frac) + next * frac) * 0.9;
            left += value;
            right += value;
            self.chime_pos += self.chime_step.max(0.01);
        }

        let transient = self
            .transmitter
            .process((left + right) * 0.5)
            .transient_amount;

        let shaped_left = self.eq[0].process(left);
        let shaped_right = self.eq[1].process(right);
        let compressed_left = self.compressor[0].process(shaped_left);
        let compressed_right = self.compressor[1].process(shaped_right);
        // One stereo limiter sees both channels, so a peak in either pulls the
        // gain for the pair and the stereo image stays put.
        let (limited_left, limited_right) = self.limiter.process(compressed_left, compressed_right);
        left = limited_left;
        right = limited_right;

        left *= self.master_gain;
        right *= self.master_gain;
        (left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0), transient)
    }
}

/// One open output stream plus the state the command loop edits.
struct Session {
    /// Kept alive for as long as the session exists; dropping it closes audio.
    _stream: cpal::Stream,
    state: Arc<Mutex<CallbackState>>,
    logger: Arc<Mutex<AudioLogger>>,
    name: String,
    sample_rate: f32,
    /// The PipeWire/Pulse sink this stream was routed to, if known. A reconnecting
    /// Bluetooth headset gets a new sink name, so the audio thread watches this.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    sink: Option<String>,
}

/// The engine handle held by Tauri. Cheap to clone the shared state, owns the
/// command channel to the audio thread.
pub struct NativeEngine {
    commands: Sender<EngineCommand>,
    shared: Arc<Shared>,
    logger: LoggerSlot,
    thread: Option<JoinHandle<()>>,
}

impl NativeEngine {
    /// Opens the preferred output device and keeps the stream alive.
    pub fn start() -> Result<Self, String> {
        Self::start_with(None, false)
    }

    /// Opens a named device (or the platform preference when `None`).
    pub fn start_with(device: Option<String>, low_latency: bool) -> Result<Self, String> {
        let (ready_tx, ready_rx) =
            mpsc::channel::<Result<(String, f32, Arc<Mutex<AudioLogger>>), String>>();
        let (command_tx, command_rx) = mpsc::channel::<EngineCommand>();
        let shared = Arc::new(Shared::default());
        let logger: LoggerSlot = Arc::new(Mutex::new(None));
        let thread_shared = Arc::clone(&shared);
        let thread_logger = Arc::clone(&logger);

        let thread = std::thread::Builder::new()
            .name("openbeats-audio".into())
            .spawn(move || {
                audio_thread(
                    command_rx,
                    thread_shared,
                    thread_logger,
                    ready_tx,
                    device,
                    low_latency,
                )
            })
            .map_err(|e| format!("could not start the audio thread: {e}"))?;

        ready_rx
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| "the audio device did not open in time".to_string())??;

        Ok(Self {
            commands: command_tx,
            shared,
            logger,
            thread: Some(thread),
        })
    }

    pub fn sample_rate(&self) -> f32 {
        load_f32(&self.shared.sample_rate)
    }

    /// The recovery ring buffer of the current stream, if one is open.
    pub fn logger(&self) -> Option<Arc<Mutex<AudioLogger>>> {
        self.logger.lock().ok().and_then(|slot| slot.clone())
    }

    pub fn device_name(&self) -> String {
        self.shared
            .device
            .lock()
            .map(|name| name.clone())
            .unwrap_or_default()
    }

    pub fn play(&self, project: PlaybackProject) -> Result<(), String> {
        let plugin_inserts = match prepare_plugin_inserts(&project, self.sample_rate()) {
            Ok(inserts) => inserts,
            Err(error) => {
                clear_plugin_controls(&self.shared);
                return Err(error);
            }
        };
        store_plugin_controls(&self.shared, &project, &plugin_inserts);
        self.commands
            .send(EngineCommand::Play {
                project,
                plugin_inserts,
            })
            .map_err(|_| {
                clear_plugin_controls(&self.shared);
                "the audio engine stopped".to_string()
            })
    }

    pub fn capture_plugin_states(
        &self,
    ) -> Result<Vec<(usize, String, Option<Vec<u8>>, HashMap<u32, f64>)>, String> {
        let controls = self
            .shared
            .plugin_controls
            .lock()
            .map_err(|_| "the plugin state is unavailable".to_string())?
            .clone();
        controls
            .into_iter()
            .map(|(strip, plugin_id, control)| {
                let state = control.save_state()?;
                let parameters = control
                    .parameters()?
                    .into_iter()
                    .filter(|parameter| !parameter.readonly)
                    .map(|parameter| (parameter.id, parameter.value))
                    .collect();
                Ok((strip, plugin_id, state, parameters))
            })
            .collect()
    }

    pub fn set_plugin_parameter(
        &self,
        strip_id: usize,
        plugin_id: &str,
        parameter_id: u32,
        value: f64,
    ) -> Result<bool, String> {
        let control = self
            .shared
            .plugin_controls
            .lock()
            .map_err(|_| "the plugin control channel is unavailable".to_string())?
            .iter()
            .find(|(strip, id, _)| *strip == strip_id && id == plugin_id)
            .map(|(_, _, control)| control.clone());
        let Some(control) = control else {
            return Ok(false);
        };
        control.set_parameter(parameter_id, value)?;
        Ok(true)
    }

    pub fn set_plugin_gui_open(
        &self,
        strip_id: usize,
        plugin_id: &str,
        open: bool,
        parent_x11: Option<u64>,
    ) -> Result<bool, String> {
        let control = self
            .shared
            .plugin_controls
            .lock()
            .map_err(|_| "the plugin control channel is unavailable".to_string())?
            .iter()
            .find(|(strip, id, _)| *strip == strip_id && id == plugin_id)
            .map(|(_, _, control)| control.clone());
        let Some(control) = control else {
            return Ok(false);
        };
        control.set_gui_open(open, parent_x11)?;
        Ok(true)
    }

    pub fn stop(&self) {
        let _ = self.commands.send(EngineCommand::Stop);
    }

    pub fn set_master_gain(&self, gain: f32) {
        let _ = self.commands.send(EngineCommand::SetMasterGain(gain));
    }

    pub fn set_cue_gain(&self, gain: f32) {
        let _ = self.commands.send(EngineCommand::SetCueGain(gain));
    }

    /// Rebuilds the stream on `name`, or the platform preference when `None`.
    pub fn select_device(&self, name: Option<String>) -> Result<(), String> {
        self.commands
            .send(EngineCommand::SwitchDevice(name))
            .map_err(|_| "the audio engine stopped".to_string())
    }

    /// Reopens the stream with the device minimum buffer (`on`) or its default.
    pub fn set_low_latency(&self, on: bool) -> Result<(), String> {
        self.commands
            .send(EngineCommand::SetLowLatency(on))
            .map_err(|_| "the audio engine stopped".to_string())
    }

    /// Reopens the stream with a device and latency setting in one rebuild.
    pub fn reconfigure(&self, device: Option<String>, low_latency: bool) -> Result<(), String> {
        self.commands
            .send(EngineCommand::Reconfigure {
                device,
                low_latency,
            })
            .map_err(|_| "the audio engine stopped".to_string())
    }

    pub fn test_tone(&self, seconds: f32) {
        let _ = self.commands.send(EngineCommand::TestTone(seconds));
    }

    /// Peak and RMS of what the engine actually rendered over the last
    /// `seconds`, read from the recovery ring on the caller's thread. This is
    /// the measurement that separates "the engine produced sound" from "the
    /// device asked for buffers and got silence"; the meters alone cannot,
    /// because they are what the engine thinks it sent.
    pub fn rendered_levels(&self, seconds: f32) -> Option<(f32, f32)> {
        let logger = self.logger.lock().ok()?.clone()?;
        let samples = logger.lock().ok()?.recent(seconds.clamp(0.1, 60.0));
        if samples.is_empty() {
            return None;
        }
        let peak = samples
            .iter()
            .fold(0.0f32, |acc, sample| acc.max(sample.abs()));
        let sum: f64 = samples
            .iter()
            .map(|sample| (*sample as f64) * (*sample as f64))
            .sum();
        let rms = (sum / samples.len() as f64).sqrt() as f32;
        Some((peak, rms))
    }

    /// The last `seconds` of rendered master audio (interleaved stereo) and its
    /// sample rate, for the analyzer panel.
    pub fn recent_master(&self, seconds: f32) -> Option<(f32, Vec<f32>)> {
        let logger = self.logger.lock().ok()?.clone()?;
        let logger = logger.lock().ok()?;
        Some((
            logger.sample_rate(),
            logger.recent(seconds.clamp(0.05, 4.0)),
        ))
    }

    /// Plays one note outside the transport, for instrument audition.
    pub fn preview_note(&self, channel: PlaybackChannel, pitch: u8, velocity: f32, seconds: f32) {
        let _ = self.commands.send(EngineCommand::PreviewNote {
            channel,
            pitch,
            velocity,
            seconds,
        });
    }

    /// Releases held audition notes of `pitch`.
    pub fn release_preview(&self, pitch: u8) {
        let _ = self.commands.send(EngineCommand::PreviewNoteOff(pitch));
    }

    /// A single metronome click, independent of playback.
    pub fn click(&self, accent: bool) {
        let _ = self.commands.send(EngineCommand::Click(accent));
    }

    /// Moves the sequencer while the stream keeps running.
    pub fn seek(&self, step: u32) -> Result<(), String> {
        self.commands
            .send(EngineCommand::Seek(step))
            .map_err(|_| "the audio engine stopped".to_string())
    }

    /// Plays the bundled startup chime through the main output stream.
    pub fn chime(&self) -> Result<(), String> {
        let (samples, rate) = crate::chime::bundled()?;
        self.commands
            .send(EngineCommand::Chime(samples, rate))
            .map_err(|_| "the audio engine stopped".to_string())
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let peak = load_f32(&self.shared.meter_left).max(load_f32(&self.shared.meter_right));
        EngineSnapshot {
            playing: self.shared.playing.load(Ordering::Relaxed) == 1,
            step: self.shared.step.load(Ordering::Relaxed),
            meter_left: load_f32(&self.shared.meter_left),
            meter_right: load_f32(&self.shared.meter_right),
            // Copy, then zero in place: the callback keeps the capacity.
            strip_meters: self
                .shared
                .strip_meters
                .lock()
                .map(|mut m| {
                    let out = m.clone();
                    m.iter_mut().for_each(|e| e.1 = 0.0);
                    out
                })
                .unwrap_or_default(),
            voices: self.shared.voices.load(Ordering::Relaxed),
            transient: load_f32(&self.shared.transient),
            stream_errors: self.shared.stream_errors.load(Ordering::Relaxed),
            sample_rate: load_f32(&self.shared.sample_rate),
            device: self.device_name(),
            latency_ms: load_f32(&self.shared.latency_ms),
            channels: self.shared.channels.load(Ordering::Relaxed),
            device_swaps: self.shared.device_swaps.load(Ordering::Relaxed),
            callbacks: self.shared.callbacks.load(Ordering::Relaxed),
            peak,
            peak_db: if peak > 0.0 {
                20.0 * peak.log10()
            } else {
                -120.0
            },
            buffer_frames: self.shared.buffer_frames.load(Ordering::Relaxed),
            interval_max_ms: self.shared.interval_max_us.load(Ordering::Relaxed) as f32 / 1_000.0,
            deadline_misses: self.shared.deadline_misses.load(Ordering::Relaxed),
            dsp_load: self.shared.dsp_load_pm.load(Ordering::Relaxed) as f32 / 1_000.0,
            dsp_peak: self.shared.dsp_peak_pm.swap(0, Ordering::Relaxed) as f32 / 1_000.0,
            sink: self
                .shared
                .sink
                .lock()
                .map(|sink| sink.clone())
                .unwrap_or_default(),
            host: self
                .shared
                .host
                .lock()
                .map(|host| host.clone())
                .unwrap_or_default(),
            stall_reopens: self.shared.stall_reopens.load(Ordering::Relaxed),
            last_reopen: self
                .shared
                .reopen_log
                .lock()
                .map(|line| line.clone())
                .unwrap_or_default(),
            last_error: self
                .shared
                .last_error
                .lock()
                .map(|error| error.clone())
                .unwrap_or_default(),
            failed_plugin_strips: self
                .shared
                .plugin_status
                .lock()
                .map(|statuses| {
                    statuses
                        .iter()
                        .filter_map(|(strip, status)| {
                            (status.load(Ordering::Acquire) == crate::plugin::STATUS_FAILED)
                                .then_some(*strip)
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Friendly names of the available output devices.
    pub fn devices() -> Vec<String> {
        list_devices()
            .outputs
            .into_iter()
            .map(|info| info.friendly_name)
            .collect()
    }
}

impl Drop for NativeEngine {
    fn drop(&mut self) {
        let _ = self.commands.send(EngineCommand::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Formats the renderer can convert from `f32` without a custom I24 path.
fn output_format_supported(format: SampleFormat) -> bool {
    matches!(
        format,
        SampleFormat::F32
            | SampleFormat::F64
            | SampleFormat::I8
            | SampleFormat::I16
            | SampleFormat::I32
            | SampleFormat::U8
            | SampleFormat::U16
    )
}

/// Some ALSA devices advertise I24/U24 as their default but cannot open a
/// stream with the formats this renderer supports. Pick the first compatible
/// configuration instead of reporting the device as unusable or opening it with
/// a format that immediately fails.
fn choose_output_config(device: &cpal::Device) -> Result<cpal::SupportedStreamConfig, String> {
    if let Ok(config) = device.default_output_config() {
        if output_format_supported(config.sample_format()) {
            return Ok(config);
        }
    }
    device
        .supported_output_configs()
        .map_err(|err| err.to_string())?
        .find(|range| output_format_supported(range.sample_format()))
        .map(|range| range.with_max_sample_rate())
        .ok_or_else(|| "it has no sample format this engine can render".to_string())
}

/// A device is only useful to the app when the host reports at least one
/// stream configuration this renderer can open. Broken/ghost endpoints are
/// filtered out here.
fn has_output_config(device: &cpal::Device) -> bool {
    device
        .supported_output_configs()
        .map(|mut configs| configs.any(|range| output_format_supported(range.sample_format())))
        .unwrap_or(false)
}

/// Input capture understands F32, I16 and U16, so only advertise devices that
/// can provide one of those native formats.
fn host_by_name(name: &str) -> Option<cpal::Host> {
    cpal::available_hosts()
        .into_iter()
        .find(|id| id.name().eq_ignore_ascii_case(name))
        .and_then(|id| cpal::host_from_id(id).ok())
}

/// The desktop picker sends host-qualified ids. Honour the host (WASAPI vs
/// ASIO on Windows, CoreAudio on macOS) instead of searching only the default
/// backend, otherwise a selected device can silently open on another host.
fn configured_host() -> cpal::Host {
    #[cfg(target_os = "windows")]
    {
        for name in ["WASAPI", "ASIO"] {
            if let Some(host) = host_by_name(name) {
                return host;
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(host) = cpal::host_from_id(cpal::HostId::CoreAudio) {
            return host;
        }
    }
    cpal::default_host()
}

fn has_input_config(device: &cpal::Device) -> bool {
    device
        .supported_input_configs()
        .map(|mut configs| {
            configs.any(|range| {
                matches!(
                    range.sample_format(),
                    SampleFormat::F32 | SampleFormat::I16 | SampleFormat::U16
                )
            })
        })
        .unwrap_or(false)
}

/// Every input and output device on every available CPAL host, for the Audio
/// settings tab. Windows exposes WASAPI (and ASIO when built in), macOS exposes
/// CoreAudio, and Linux exposes ALSA/JACK as available.
pub fn list_devices() -> AudioDevices {
    let mut devices = AudioDevices::default();

    #[cfg(target_os = "linux")]
    let pulse_outputs = crate::linux_audio::outputs();
    #[cfg(target_os = "linux")]
    let pulse_inputs = crate::linux_audio::inputs();
    #[cfg(target_os = "linux")]
    let default_output_label = pulse_outputs
        .iter()
        .find(|endpoint| endpoint.is_default)
        .map(|endpoint| endpoint.label.clone());
    #[cfg(target_os = "linux")]
    let default_input_label = pulse_inputs
        .iter()
        .find(|endpoint| endpoint.is_default)
        .map(|endpoint| endpoint.label.clone());
    #[cfg(target_os = "linux")]
    let names = crate::linux_audio::FriendlyNames::new();
    // Aligned with `devices.outputs` as it is built below.
    #[cfg(target_os = "linux")]
    let mut raw_is_bridge: Vec<bool> = Vec::new();

    for host_id in cpal::available_hosts() {
        let Ok(host) = cpal::host_from_id(host_id) else {
            continue;
        };
        let host_name = host.id().name().to_string();
        let default_output = host.default_output_device().and_then(|d| d.name().ok());
        let default_input = host.default_input_device().and_then(|d| d.name().ok());

        if let Ok(outputs) = host.output_devices() {
            for device in outputs {
                let Ok(name) = device.name() else { continue };
                if !has_output_config(&device) {
                    continue;
                }
                #[cfg(target_os = "linux")]
                let friendly_name = names.label(&name, default_output_label.as_deref());
                #[cfg(not(target_os = "linux"))]
                let friendly_name = name.clone();
                #[cfg(target_os = "linux")]
                raw_is_bridge.push(crate::linux_audio::is_server_bridge(&name));
                devices.outputs.push(DeviceInfo {
                    id: devices::device_id(&host_name, &name),
                    is_default: default_output.as_deref() == Some(name.as_str()),
                    friendly_name,
                });
            }
        }

        if let Ok(inputs) = host.input_devices() {
            for device in inputs {
                let Ok(name) = device.name() else { continue };
                if !has_input_config(&device) {
                    continue;
                }
                #[cfg(target_os = "linux")]
                let friendly_name = names.label(&name, default_input_label.as_deref());
                #[cfg(not(target_os = "linux"))]
                let friendly_name = name.clone();
                devices.inputs.push(DeviceInfo {
                    id: devices::device_id(&host_name, &name),
                    is_default: default_input.as_deref() == Some(name.as_str()),
                    friendly_name,
                });
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        // Hide ALSA's generic entries only when a bridge PCM is really
        // enumerated. `default`/`sysdefault` exist on every machine, so a
        // successful `pactl` listing proves nothing about the bridge: hiding the
        // raw devices then removed the only entries that could make sound.
        if !pulse_outputs.is_empty() && raw_is_bridge.iter().any(|is_bridge| *is_bridge) {
            let mut flags = raw_is_bridge.into_iter();
            devices.outputs.retain(|_| !flags.next().unwrap_or(false));
        }

        let mut endpoints: Vec<DeviceInfo> = pulse_outputs
            .iter()
            .map(|endpoint| DeviceInfo {
                id: devices::device_id("PulseAudio", &format!("sink:{}", endpoint.name)),
                friendly_name: endpoint.label.clone(),
                is_default: endpoint.is_default,
            })
            .collect();
        endpoints.append(&mut devices.outputs);
        devices.outputs = endpoints;
    }

    devices
}

/// Whether the native engine can actually reach the system sound server.
///
/// - `"ok"`: a `pulse`/`pipewire` ALSA PCM is enumerated.
/// - `"missing-bridge"`: PipeWire/PulseAudio answered `pactl` (so it is running
///   and has sinks) but no ALSA bridge PCM exists. CPAL speaks ALSA, so there is
///   no audible device to open until the bridge package is installed.
/// - `"no-server"`: `pactl` listed no sinks either — a different problem.
///
/// Only `default`/`sysdefault` are ignored on purpose: ALSA always enumerates
/// them, so they cannot prove a bridge is present.
pub fn bridge_status() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        if crate::linux_audio::outputs().is_empty() {
            return "no-server";
        }
        let host = cpal::default_host();
        let has_bridge = host
            .output_devices()
            .map(|devices| {
                devices.into_iter().any(|device| {
                    device
                        .name()
                        .map(|name| crate::linux_audio::is_server_bridge(&name))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if has_bridge {
            "ok"
        } else {
            "missing-bridge"
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        "ok"
    }
}

/// Builds the output stream for one configuration.
///
/// Kept separate from `open_session` so a rejected fixed buffer can be retried
/// with the device default: the data callback is moved into the stream, so the
/// first attempt cannot simply be reused.
fn open_output_stream(
    name: &str,
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    sample_format: SampleFormat,
    state: &Arc<Mutex<CallbackState>>,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, String> {
    let channels = config.channels as usize;
    let error_callback = {
        let shared = Arc::clone(shared);
        move |err: cpal::StreamError| {
            shared.stream_errors.fetch_add(1, Ordering::Relaxed);
            remember_error(&shared, err.to_string());
            eprintln!("openbeats audio stream error: {err}");
        }
    };

    macro_rules! open_stream {
        ($sample:ty) => {{
            let state = Arc::clone(state);
            let shared = Arc::clone(shared);
            device.build_output_stream(
                config,
                move |data: &mut [$sample], _: &cpal::OutputCallbackInfo| {
                    render::<$sample>(&state, &shared, data, channels)
                },
                error_callback,
                None,
            )
        }};
    }

    let built = match sample_format {
        SampleFormat::F32 => open_stream!(f32),
        SampleFormat::F64 => open_stream!(f64),
        SampleFormat::I8 => open_stream!(i8),
        SampleFormat::I16 => open_stream!(i16),
        SampleFormat::I32 => open_stream!(i32),
        SampleFormat::U8 => open_stream!(u8),
        SampleFormat::U16 => open_stream!(u16),
        other => {
            return Err(format!(
                "the output device \"{name}\" uses an unsupported sample format ({other:?})"
            ))
        }
    };

    built.map_err(|err| format!("could not open the output stream on \"{name}\": {err}"))
}

/// Opens the chosen device and starts its stream.
fn open_session(
    requested: Option<&str>,
    low_latency: bool,
    forced_buffer: Option<u32>,
    shared: &Arc<Shared>,
    logger_slot: &LoggerSlot,
) -> Result<Session, String> {
    let requested_name = requested.and_then(devices::requested_device_name);
    #[cfg(target_os = "linux")]
    let requested_sink = requested.and_then(devices::requested_sink);
    #[cfg(target_os = "linux")]
    let route_state = crate::linux_audio::route_state();
    #[cfg(target_os = "linux")]
    let sink = match route_state.as_ref() {
        Some(state) => state.target_sink(requested_sink),
        None => requested_sink.map(str::to_string),
    };
    #[cfg(not(target_os = "linux"))]
    let sink: Option<String> = None;

    let host = requested
        .and_then(|id| devices::split_device_id(id).0)
        .and_then(host_by_name)
        .unwrap_or_else(configured_host);
    let default_name = host.default_output_device().and_then(|d| d.name().ok());

    let mut devices = Vec::new();
    let mut candidates = Vec::new();
    if let Ok(outputs) = host.output_devices() {
        for device in outputs {
            let Ok(name) = device.name() else { continue };
            candidates.push(Candidate {
                is_default: default_name.as_deref() == Some(name.as_str()),
                name,
            });
            devices.push(device);
        }
    }

    // PipeWire/PulseAudio is the audible path on most Linux desktops; ALSA's
    // default PCM may be a null sink, so prefer the bridge there.
    let index = devices::pick(&candidates, requested_name, cfg!(target_os = "linux"))
        .ok_or_else(|| "no audio output device was found".to_string())?;
    let device = &devices[index];
    let name = candidates[index].name.clone();
    // Recorded once when the stream opens, not in the callback: the UI needs to
    // say which node it is connected to, and asking the server from the audio
    // thread would block it.
    if let Ok(mut slot) = shared.sink.lock() {
        *slot = sink.clone().unwrap_or_default();
    }
    if let Ok(mut slot) = shared.host.lock() {
        *slot = host.id().name().to_string();
    }

    #[cfg(target_os = "linux")]
    let _route = crate::linux_audio::route_sink(sink.as_deref());
    #[cfg(target_os = "linux")]
    if requested_sink.is_some() && sink.as_deref() != requested_sink {
        eprintln!(
            "openbeats: saved output \"{}\" is unavailable; using \"{}\"",
            requested_sink.unwrap_or_default(),
            sink.as_deref().unwrap_or("the system default")
        );
    }

    let supported = choose_output_config(device).map_err(|err| {
        format!("the output device \"{name}\" has no usable configuration: {err}")
    })?;
    let sample_format = supported.sample_format();
    let mut config: cpal::StreamConfig = supported.clone().into();
    let mut minimum = match supported.buffer_size() {
        SupportedBufferSize::Range { min, .. } => *min,
        SupportedBufferSize::Unknown => 256,
    };
    // PipeWire grants one quantum for the whole graph, so a 32-frame request
    // makes every other app on the machine run at 32 frames. A Bluetooth A2DP
    // link cannot sustain that, and the result is chopping or silence. Keep a
    // floor; Bluetooth gets a larger one because encoding and retransmission
    // add their own latency regardless.
    #[cfg(target_os = "linux")]
    {
        let bluetooth = sink
            .as_deref()
            .map(|name| name.to_ascii_lowercase().contains("bluez"))
            .unwrap_or(false);
        minimum = minimum.max(if bluetooth { 1024 } else { 256 });
    }
    let mut low_latency = low_latency;
    if low_latency {
        config.buffer_size = cpal::BufferSize::Fixed(minimum.max(32));
    }
    // A stall reopen overrides the request: the whole point is to stop asking
    // for the buffer that just failed.
    if let Some(frames) = forced_buffer {
        config.buffer_size = cpal::BufferSize::Fixed(frames.max(32));
    }
    let sample_rate = config.sample_rate.0 as f32;
    let channels = config.channels as usize;

    let logger = Arc::new(Mutex::new(AudioLogger::new(sample_rate, 60.0)));
    let state = Arc::new(Mutex::new(CallbackState::new(
        sample_rate,
        Arc::clone(&logger),
    )));
    if let Ok(mut guard) = state.lock() {
        guard.cue_gain = load_f32(&shared.cue_gain);
    }

    // A fixed period size is a request, not a requirement: several backends —
    // the PipeWire/PulseAudio ALSA plugins among them — reject it and then fail
    // the whole stream. Falling back keeps sound instead of muting the app.
    let stream = match open_output_stream(&name, device, &config, sample_format, &state, shared) {
        Ok(stream) => stream,
        Err(first) if low_latency => {
            eprintln!("openbeats: {first}; retrying with the device default buffer");
            config.buffer_size = cpal::BufferSize::Default;
            low_latency = false;
            open_output_stream(&name, device, &config, sample_format, &state, shared)?
        }
        Err(err) => return Err(err),
    };
    // With the default buffer size the device picks the period, so report a
    // conservative estimate rather than pretending the minimum is in use.
    let estimate = if low_latency { minimum.max(32) } else { 1024 };
    let latency_ms = estimate as f32 * 1000.0 / sample_rate.max(1.0);

    stream
        .play()
        .map_err(|err| format!("could not start the output stream on \"{name}\": {err}"))?;

    if let Ok(mut slot) = logger_slot.lock() {
        *slot = Some(Arc::clone(&logger));
    }
    clear_error(shared);
    store_f32(&shared.sample_rate, sample_rate);
    store_f32(&shared.latency_ms, latency_ms);
    shared.channels.store(channels as u32, Ordering::Relaxed);
    if let Ok(mut current) = shared.device.lock() {
        *current = name.clone();
    }

    println!(
        "openbeats: opened output \"{name}\" ({channels} ch, {sample_rate:.0} Hz, {sample_format:?}, \
         ~{latency_ms:.1} ms, low latency: {low_latency})"
    );

    Ok(Session {
        _stream: stream,
        state,
        logger,
        name,
        sample_rate,
        sink,
    })
}

fn apply_command(state: &mut CallbackState, shared: &Arc<Shared>, command: EngineCommand) {
    match command {
        EngineCommand::Play {
            project,
            plugin_inserts,
        } => {
            state.master_gain = project.master_gain.clamp(0.0, 2.0);
            state.voice_pool.all_notes_off();
            if let Ok(mut statuses) = shared.plugin_status.lock() {
                *statuses = plugin_inserts
                    .iter()
                    .map(|(strip, processor)| (*strip, processor.failure_status()))
                    .collect();
            }
            state.graph = Some(ProjectGraph::new(
                project,
                state.sample_rate,
                plugin_inserts,
            ));
            shared.playing.store(1, Ordering::Relaxed);
        }

        EngineCommand::Stop => {
            if let Some(graph) = state.graph.as_mut() {
                graph.stop();
            }
            state.voice_pool.all_notes_off();
            shared.playing.store(0, Ordering::Relaxed);
        }
        EngineCommand::SetMasterGain(gain) => state.master_gain = gain.clamp(0.0, 2.0),
        EngineCommand::SetCueGain(gain) => {
            state.cue_gain = gain.clamp(0.0, 2.0);
            store_f32(&shared.cue_gain, state.cue_gain);
        }
        EngineCommand::TestTone(seconds) => state.tone_seconds_left = seconds.max(0.0),
        EngineCommand::PreviewNote {
            channel,
            pitch,
            velocity,
            seconds,
        } => {
            state.voice_pool.trigger_panned(
                &channel,
                pitch,
                velocity.clamp(0.05, 1.0),
                seconds.clamp(0.05, 30.0),
                channel.gain.clamp(0.05, 2.0),
                channel.pan.clamp(-1.0, 1.0),
            );
        }
        EngineCommand::PreviewNoteOff(pitch) => state.voice_pool.release_pitch(pitch),
        EngineCommand::Click(accent) => state.trigger_click(accent),
        EngineCommand::Seek(step) => {
            state.voice_pool.all_notes_off();
            if let Some(graph) = state.graph.as_mut() {
                graph.seek(step);
            }
            shared.step.store(step, Ordering::Relaxed);
        }
        EngineCommand::Chime(samples, rate) => {
            state.chime = samples;
            state.chime_pos = 0.0;
            state.chime_step = rate as f32 / state.sample_rate.max(1.0);
        }
        // Handled by the session loop, which has to drop and rebuild the stream.
        EngineCommand::SwitchDevice(_)
        | EngineCommand::SetLowLatency(_)
        | EngineCommand::Reconfigure { .. } => {}
        EngineCommand::Shutdown => {}
    }
}

fn prepare_plugin_inserts(
    project: &PlaybackProject,
    sample_rate: f32,
) -> Result<Vec<(usize, PluginProcessor)>, String> {
    let mut inserts = Vec::new();
    for strip in &project.mixer.strips {
        if let Some(plugin) = &strip.clap_plugin {
            let helper = project.plugin_helper.as_deref().ok_or_else(|| {
                format!(
                    "cannot load CLAP plugin '{}' because the Linux helper is unavailable",
                    plugin.name
                )
            })?;
            let processor = PluginProcessor::launch(
                helper,
                &plugin.id,
                sample_rate,
                DEFAULT_PLUGIN_QUANTUM,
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

fn store_plugin_controls(
    shared: &Shared,
    project: &PlaybackProject,
    plugin_inserts: &[(usize, PluginProcessor)],
) {
    if let Ok(mut controls) = shared.plugin_controls.lock() {
        *controls = plugin_inserts
            .iter()
            .filter_map(|(strip, processor)| {
                project
                    .mixer
                    .strips
                    .iter()
                    .find(|candidate| candidate.id == *strip)
                    .and_then(|candidate| candidate.clap_plugin.as_ref())
                    .map(|plugin| (*strip, plugin.id.clone(), processor.control()))
            })
            .collect();
    }
}

fn clear_plugin_controls(shared: &Shared) {
    if let Ok(mut controls) = shared.plugin_controls.lock() {
        controls.clear();
    }
}

fn audio_thread(
    commands: Receiver<EngineCommand>,
    shared: Arc<Shared>,
    logger_slot: LoggerSlot,
    ready: Sender<Result<(String, f32, Arc<Mutex<AudioLogger>>), String>>,
    initial_device: Option<String>,
    initial_low_latency: bool,
) {
    let mut ready = Some(ready);
    let mut requested = initial_device;
    let mut low_latency = initial_low_latency;
    let mut last_project: Option<PlaybackProject> = None;
    // A stall-triggered reopen can ask for a specific buffer size. It is cleared
    // on any explicit user change, so the next stall starts the ladder again.
    let mut forced_buffer: Option<u32> = None;
    let mut stall_policy = StallPolicy::new();
    let stall_clock = Instant::now();
    let mut stall_gave_up = false;
    // Diagnostic line: off by default; RUST_LOG=debug (or trace/info) turns it
    // on. Rate-limited to one line every five seconds regardless of callbacks.
    let debug_log = std::env::var("RUST_LOG")
        .map(|value| {
            let value = value.to_ascii_lowercase();
            value.contains("debug") || value.contains("trace") || value.contains("info")
        })
        .unwrap_or(false);
    let mut last_log = Instant::now();
    let mut seen_log_tick = shared.log_tick.load(Ordering::Relaxed);

    loop {
        // Keep the user's preference even when it is temporarily unavailable.
        // A Bluetooth headset that vanished for a second must be picked up when
        // it reappears, rather than being replaced permanently by the fallback.
        let session = loop {
            match open_session(
                requested.as_deref(),
                low_latency,
                forced_buffer,
                &shared,
                &logger_slot,
            ) {
                Ok(session) => break session,
                Err(err) => {
                    remember_error(&shared, &err);
                    if ready.is_some() && requested.is_none() {
                        if let Some(tx) = ready.take() {
                            let _ = tx.send(Err(err));
                        }
                        return;
                    }
                    if requested.is_some() {
                        eprintln!(
                            "openbeats: saved output failed ({err}); trying the system default"
                        );
                        match open_session(None, low_latency, forced_buffer, &shared, &logger_slot)
                        {
                            Ok(session) => break session,
                            Err(fallback_err) => {
                                if let Some(tx) = ready.take() {
                                    let _ = tx.send(Err(format!(
                                        "{err}; system default: {fallback_err}"
                                    )));
                                    return;
                                }
                                eprintln!(
                                    "openbeats: could not reopen the audio device ({fallback_err}); retrying"
                                );
                                std::thread::sleep(Duration::from_millis(750));
                                continue;
                            }
                        }
                    }
                    if let Some(tx) = ready.take() {
                        let _ = tx.send(Err(err));
                        return;
                    }
                    eprintln!("openbeats: could not reopen the audio device ({err}); retrying");
                    std::thread::sleep(Duration::from_millis(750));
                }
            }
        };

        // A stream rebuild replaces the callback state. If the transport was
        // rolling, put the sequencer back at the last rendered step instead of
        // silently dropping playback along with the old device.
        if shared.playing.load(Ordering::Relaxed) == 1 {
            if let Some(mut project) = last_project.clone() {
                project.start_step = shared.step.load(Ordering::Relaxed);
                let plugin_inserts = match prepare_plugin_inserts(&project, session.sample_rate) {
                    Ok(inserts) => inserts,
                    Err(error) => {
                        remember_error(&shared, &error);
                        Vec::new()
                    }
                };
                store_plugin_controls(&shared, &project, &plugin_inserts);
                if let Ok(mut state) = session.state.lock() {
                    apply_command(
                        &mut state,
                        &shared,
                        EngineCommand::Play {
                            project,
                            plugin_inserts,
                        },
                    );
                }
            }
        }

        if let Some(tx) = ready.take() {
            let _ = tx.send(Ok((
                session.name.clone(),
                session.sample_rate,
                Arc::clone(&session.logger),
            )));
        }

        let error_baseline = shared.stream_errors.load(Ordering::Relaxed);
        let mut callback_count = shared.callbacks.load(Ordering::Relaxed);
        let mut last_progress = Instant::now();
        #[cfg(target_os = "linux")]
        let mut route_check = Instant::now();
        let mut device_check = Instant::now();
        let mut stream_failed = false;

        // Every exit from this loop either returns or reopens the stream.
        loop {
            match commands.recv_timeout(Duration::from_millis(250)) {
                Ok(EngineCommand::Shutdown) => return,
                Ok(EngineCommand::SwitchDevice(name)) => {
                    requested = name;
                    forced_buffer = None;
                    stall_policy = StallPolicy::new();
                    stall_gave_up = false;
                    break;
                }
                Ok(EngineCommand::SetLowLatency(on)) => {
                    low_latency = on;
                    forced_buffer = None;
                    stall_policy = StallPolicy::new();
                    stall_gave_up = false;
                    break;
                }
                Ok(EngineCommand::Reconfigure {
                    device,
                    low_latency: next_low_latency,
                }) => {
                    requested = device;
                    low_latency = next_low_latency;
                    forced_buffer = None;
                    stall_policy = StallPolicy::new();
                    stall_gave_up = false;
                    break;
                }
                Ok(command) => {
                    let is_play = matches!(&command, EngineCommand::Play { .. });
                    if let EngineCommand::Play { project, .. } = &command {
                        last_project = Some(project.clone());
                    }
                    if matches!(&command, EngineCommand::Stop) {
                        last_project = None;
                    }
                    match session.state.lock() {
                        Ok(mut guard) => apply_command(&mut guard, &shared, command),
                        Err(_) => break,
                    }
                    if is_play {
                        // Give a newly opened stream time to deliver its first
                        // callback before the no-callback watchdog can fire.
                        last_progress = Instant::now();
                        // Pressing play is a fresh attempt: clear a give-up so a
                        // user who changed something can retry without restarting.
                        stall_policy = StallPolicy::new();
                        stall_gave_up = false;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if shared.stream_errors.load(Ordering::Relaxed) > error_baseline {
                        eprintln!("openbeats: the audio device failed; reopening the saved route");
                        stream_failed = true;
                        break;
                    }

                    if debug_log && last_log.elapsed() >= Duration::from_secs(5) {
                        let tick = shared.log_tick.load(Ordering::Relaxed);
                        if tick != seen_log_tick {
                            seen_log_tick = tick;
                            last_log = Instant::now();
                            let peak =
                                load_f32(&shared.meter_left).max(load_f32(&shared.meter_right));
                            eprintln!(
                                "openbeats: audio flowing on '{}' at {} Hz, buffer {} frames, \
                                 {} callbacks, peak {:.3}, playing {}",
                                session.name,
                                session.sample_rate,
                                shared.buffer_frames.load(Ordering::Relaxed),
                                shared.callbacks.load(Ordering::Relaxed),
                                peak,
                                shared.playing.load(Ordering::Relaxed) == 1,
                            );
                        }
                    }

                    let now_ms = stall_clock.elapsed().as_millis() as u64;
                    let callbacks = shared.callbacks.load(Ordering::Relaxed);
                    if callbacks != callback_count {
                        callback_count = callbacks;
                        last_progress = Instant::now();
                        stall_policy.on_healthy(now_ms);
                    } else if !stall_gave_up
                        && is_stalled(
                            false,
                            shared.playing.load(Ordering::Relaxed) == 1,
                            last_progress.elapsed().as_millis() as u64,
                        )
                    {
                        let silent_ms = last_progress.elapsed().as_millis() as u64;
                        match stall_policy.on_stall(now_ms) {
                            StallAction::Reopen {
                                attempt,
                                buffer_frames,
                            } => {
                                let granted = shared.buffer_frames.load(Ordering::Relaxed);
                                let line = reopen_line(
                                    attempt,
                                    "no callback while playing",
                                    silent_ms,
                                    buffer_frames,
                                    granted,
                                );
                                remember_reopen(&shared, &line);
                                eprintln!("openbeats: {line}");
                                forced_buffer = Some(buffer_frames);
                                break;
                            }
                            StallAction::GiveUp { attempts } => {
                                let granted = shared.buffer_frames.load(Ordering::Relaxed);
                                let message = give_up_message(
                                    attempts,
                                    forced_buffer.unwrap_or(granted),
                                    granted,
                                    low_latency,
                                );
                                remember_error(&shared, &message);
                                eprintln!("openbeats: {message}");
                                // Stop reopening. The stream is left as it is and
                                // the UI keeps showing the error with its stats.
                                stall_gave_up = true;
                            }
                        }
                    }

                    #[cfg(target_os = "linux")]
                    if route_check.elapsed() >= Duration::from_secs(1) {
                        route_check = Instant::now();
                        let follows_default = requested
                            .as_deref()
                            .map(|id| devices::requested_sink(id).is_some())
                            .unwrap_or(true);
                        if follows_default {
                            if let Some(state) = crate::linux_audio::route_state() {
                                let preferred =
                                    requested.as_deref().and_then(devices::requested_sink);
                                if crate::linux_audio::should_reopen(
                                    preferred,
                                    session.sink.as_deref(),
                                    follows_default,
                                    &state,
                                ) {
                                    eprintln!(
                                        "openbeats: audio route changed; reopening {}",
                                        preferred.unwrap_or("the system default")
                                    );
                                    break;
                                }
                            }
                        }
                    }

                    // Pulse hosts use the sink watcher above. Every other host,
                    // and raw ALSA devices, use CPAL's own device list so a
                    // reconnected USB/Bluetooth endpoint is picked up again.
                    let check_physical = cfg!(not(target_os = "linux"))
                        || requested
                            .as_deref()
                            .and_then(devices::requested_device_name)
                            .is_some();
                    if check_physical && device_check.elapsed() >= Duration::from_secs(2) {
                        device_check = Instant::now();
                        let host = cpal::default_host();
                        let default_name = host.default_output_device().and_then(|d| d.name().ok());
                        let mut available = Vec::new();
                        if let Ok(outputs) = host.output_devices() {
                            for device in outputs {
                                if let Ok(name) = device.name() {
                                    available.push(name);
                                }
                            }
                        }
                        let requested_name = requested
                            .as_deref()
                            .and_then(devices::requested_device_name);
                        if devices::should_follow_device(
                            requested_name,
                            Some(&session.name),
                            default_name.as_deref(),
                            &available,
                        ) {
                            eprintln!(
                                "openbeats: output device changed; reopening {}",
                                requested_name.unwrap_or("the system default")
                            );
                            break;
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }

        drop(session);
        shared.device_swaps.fetch_add(1, Ordering::Relaxed);
        if stream_failed {
            // A Bluetooth reconnect can take a moment to publish its new sink.
            std::thread::sleep(Duration::from_millis(400));
        }
    }
}

fn render<T>(
    state: &Arc<Mutex<CallbackState>>,
    shared: &Arc<Shared>,
    data: &mut [T],
    channels: usize,
) where
    T: SizedSample + FromSample<f32> + Copy,
{
    // Count every callback, including one that loses the state lock, so the
    // audio thread can tell a dead stream from an idle but healthy one.
    shared.callbacks.fetch_add(1, Ordering::Relaxed);

    let mut guard = match state.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            for slot in data.iter_mut() {
                *slot = T::from_sample(0.0);
            }
            return;
        }
    };

    let frames = data.len() / channels.max(1);

    // Deadline accounting. `Instant::now()` is a vDSO read on Linux: no
    // allocation, no lock, no syscall. It is the only way to separate "the
    // device is asking for audio and we are too slow" from "the device never
    // asked", which look identical from the outside.
    shared.buffer_frames.store(frames as u32, Ordering::Relaxed);
    let now = std::time::Instant::now();
    let nominal = frames as f32 / guard.sample_rate.max(1.0) * 1_000_000.0;
    if (guard.nominal_us - nominal).abs() > 1.0 {
        guard.nominal_us = nominal;
    }
    shared.nominal_us.store(nominal as u32, Ordering::Relaxed);
    if let Some(previous) = guard.last_callback.replace(now) {
        let delta_us = now
            .duration_since(previous)
            .as_micros()
            .min(u32::MAX as u128) as u32;
        shared
            .interval_max_us
            .fetch_max(delta_us, Ordering::Relaxed);
        if delta_us as f32 > nominal * 1.5 {
            shared.deadline_misses.fetch_add(1, Ordering::Relaxed);
        }
    }

    let mut peak_left = 0.0f32;
    let mut peak_right = 0.0f32;
    let mut peak_transient = 0.0f32;
    // Clone the Arc first: borrowing the guard's field across `next_frame`
    // would conflict with the mutable borrow that call needs.
    let logger = Arc::clone(&guard.logger);
    let mut log = logger.try_lock().ok();
    let cue = guard.cue_gain;

    for frame in 0..frames {
        let (left, right, transient) = guard.next_frame();
        peak_left = peak_left.max(left.abs());
        peak_right = peak_right.max(right.abs());
        peak_transient = peak_transient.max(transient);
        if let Some(log) = log.as_mut() {
            log.push_frame(left, right);
        }
        for channel in 0..channels {
            // Outputs 1/2 carry the master, 3/4 the cue bus.
            let value = match channel {
                0 => left,
                1 => right,
                2 => left * cue,
                3 => right * cue,
                _ => (left + right) * 0.5 * cue,
            };
            data[frame * channels + channel] = T::from_sample(value);
        }
    }

    store_f32(&shared.meter_left, peak_left);
    store_f32(&shared.meter_right, peak_right);
    if let Some(mixer) = guard.graph.as_mut().and_then(ProjectGraph::mixer_mut) {
        if let Ok(mut meters) = shared.strip_meters.try_lock() {
            // Held at the maximum until the UI reads them.
            mixer.take_peaks(
                |id, peak| match meters.iter_mut().find(|m| m.0 == id as u32) {
                    Some(m) => m.1 = m.1.max(peak),
                    None => meters.push((id as u32, peak)),
                },
            );
        }
    }
    store_f32(&shared.transient, peak_transient);
    let share = dsp_share(now.elapsed().as_micros() as f32, nominal);
    guard.dsp_load = smooth_load(guard.dsp_load, share);
    shared
        .dsp_load_pm
        .store((guard.dsp_load * 1_000.0) as u32, Ordering::Relaxed);
    shared
        .dsp_peak_pm
        .fetch_max((share * 1_000.0) as u32, Ordering::Relaxed);
    let strip_voices = guard
        .graph
        .as_ref()
        .map(ProjectGraph::active_voices)
        .unwrap_or(0);
    shared.voices.store(
        (guard.voice_pool.active_voices() + strip_voices) as u32,
        Ordering::Relaxed,
    );
    let step = guard
        .graph
        .as_ref()
        .map(|graph| graph.sequencer().step())
        .unwrap_or(0);
    shared.step.store(step, Ordering::Relaxed);
    let playing = guard
        .graph
        .as_ref()
        .map(|graph| graph.sequencer().is_playing())
        .unwrap_or(false);
    shared.playing.store(u32::from(playing), Ordering::Relaxed);

    // Data-flow proof for users debugging a silent device. The callback only
    // raises a flag: formatting, env lookups and I/O happen on the command
    // thread, so a slow terminal can never hold the audio callback.
    guard.callbacks = guard.callbacks.wrapping_add(1);
    if guard.callbacks % 100 == 0 {
        shared.log_tick.fetch_add(1, Ordering::Relaxed);
    }
}

/// Fallback used when the `device` feature is off: the rest of the crate still
/// builds and tests, and the app can report a clear error.
pub fn unavailable_reason() -> &'static str {
    "This build was compiled without the native audio device layer."
}

pub const FALLBACK_SAMPLE_RATE: f32 = DEFAULT_SAMPLE_RATE;

/// Recovers the logger ring by asking a running engine; exposed through Tauri.
pub fn recover_recent(logger: &AudioLogger, seconds: f32) -> Vec<f32> {
    logger.recent(seconds)
}

#[cfg(test)]
mod dsp_load_tests {
    use super::{dsp_share, smooth_load};

    #[test]
    fn share_is_render_time_over_the_period() {
        assert!((dsp_share(2_500.0, 10_000.0) - 0.25).abs() < 1e-6);
        assert_eq!(dsp_share(1.0, 0.0), 0.0);
        assert_eq!(dsp_share(1e9, 10.0), 4.0);
    }

    #[test]
    fn smoothing_rises_fast_and_falls_slowly() {
        let up = smooth_load(0.0, 1.0);
        let down = smooth_load(1.0, 0.0);
        assert!(
            up > 1.0 - down,
            "rise {up} should outpace fall {}",
            1.0 - down
        );
        let mut load = 0.0;
        for _ in 0..200 {
            load = smooth_load(load, 0.4);
        }
        assert!((load - 0.4).abs() < 1e-3);
    }
}
