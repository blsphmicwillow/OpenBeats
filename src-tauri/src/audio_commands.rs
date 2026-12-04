//! Tauri commands for the native audio engine.
//!
//! The React frontend sends a compact JSON playback snapshot; Rust owns the
//! transport, the synth voices, the master chain and the recovery buffer.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use openbeats_audio::analyzer::SpectralAnalyzer;
use openbeats_audio::arp::{ArpEvent, Arpeggiator};
use openbeats_audio::automation::{AutomationLane, AutomationSet};
use openbeats_audio::chord::{chord_for, chord_stamp, suggest_progression, Chord};
use openbeats_audio::command::{parse_command, ParsedCommand};
use openbeats_audio::devices::AudioDevices;
use openbeats_audio::effect_graph::ModularGraph;
use openbeats_audio::engine::list_devices;
use openbeats_audio::engine::{EngineSnapshot, NativeEngine};
use openbeats_audio::melody::{self as melody_mod, MelodyOptions};
use openbeats_audio::mixer::{MixError, MixerGraph, MixerStrip};
use openbeats_audio::notes::{normalize_gains, note_name, KeyLabels};
use openbeats_audio::piano_tools::{
    arpeggiate, flam, scale_pitches, snap_to_scale, strum, ArpMode, Scale, StrumOptions, ToolNote,
};
use openbeats_audio::playlist_tools::{
    chop as chop_span, quantize_start, slice as slice_span, ClipSpan,
};
use openbeats_audio::sequencer::{PlaybackChannel, PlaybackProject};
use openbeats_audio::theme::css_variables;
use openbeats_audio::workflow::{
    auto_gain_staging, health_check, humanize, tap_tempo, Groove, HealthIssue, ProjectHealth,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State};

/// Holds the engine; the stream lives on its own thread inside it.
#[derive(Default)]
pub struct AudioState {
    engine: Arc<Mutex<Option<NativeEngine>>>,
}

#[derive(Serialize)]
pub struct PlaybackStatus {
    pub playing: bool,
    pub sample_rate: f32,
    pub device: String,
    pub voices_ready: bool,
}

#[derive(Serialize)]
pub struct CapturedPluginState {
    pub strip_id: usize,
    pub plugin_id: String,
    pub state: Option<Vec<u8>>,
    pub parameters: HashMap<u32, f64>,
}

#[derive(Serialize)]
pub struct RecoveredLog {
    pub path: String,
    pub frames: usize,
    pub seconds: f32,
    pub sample_rate: f32,
}

fn stopped_snapshot() -> EngineSnapshot {
    EngineSnapshot {
        playing: false,
        step: 0,
        meter_left: 0.0,
        meter_right: 0.0,
        strip_meters: Vec::new(),
        voices: 0,
        transient: 0.0,
        stream_errors: 0,
        sample_rate: 0.0,
        device: String::new(),
        latency_ms: 0.0,
        channels: 0,
        device_swaps: 0,
        callbacks: 0,
        peak: 0.0,
        last_error: String::new(),
        buffer_frames: 0,
        interval_max_ms: 0.0,
        deadline_misses: 0,
        dsp_load: 0.0,
        dsp_peak: 0.0,
        peak_db: -120.0,
        sink: String::new(),
        host: String::new(),
        stall_reopens: 0,
        last_reopen: String::new(),
        failed_plugin_strips: Vec::new(),
    }
}

/// Why the native engine cannot reach PipeWire/PulseAudio, if it cannot.
///
/// `"ok"`, `"missing-bridge"` (server running, no ALSA bridge PCM) or
/// `"no-server"`. The UI shows a one-time notice for `missing-bridge`, because
/// that case is silent: every device opens, nothing is audible.
#[tauri::command]
pub fn audio_bridge_status() -> String {
    openbeats_audio::engine::bridge_status().to_string()
}

const MAX_PLAYLIST_MEDIA_BYTES: usize = 500 * 1024 * 1024;
const PLAYLIST_MEDIA_EXTENSIONS: [&str; 9] = [
    "wav", "mp3", "ogg", "oga", "flac", "m4a", "aac", "aif", "aiff",
];

fn playlist_media_path(app: &AppHandle, hash: &str, extension: &str) -> Result<PathBuf, String> {
    let hash = hash.to_ascii_lowercase();
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("playlist media hash is invalid".into());
    }
    let extension = extension.to_ascii_lowercase();
    if !PLAYLIST_MEDIA_EXTENSIONS.contains(&extension.as_str()) {
        return Err("playlist media format is not supported".into());
    }
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("could not locate the app data directory: {error}"))?
        .join("playlist-media");
    Ok(directory.join(format!("{hash}.{extension}")))
}

fn hash_matches(bytes: &[u8], expected: &str) -> bool {
    format!("{:x}", Sha256::digest(bytes)) == expected
}

/// Whether media for a Playlist clip is already in the local native cache.
#[tauri::command]
pub fn has_playlist_media(app: AppHandle, hash: String, extension: String) -> Result<bool, String> {
    let path = playlist_media_path(&app, &hash, &extension)?;
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.file_type().is_file() && !metadata.file_type().is_symlink()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("could not inspect cached playlist media: {error}")),
    }
}

/// Copies verified clip media from the WebView store into the app's local cache.
#[tauri::command]
pub async fn cache_playlist_media(
    app: AppHandle,
    hash: String,
    extension: String,
    data: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = playlist_media_path(&app, &hash, &extension)?;
        let bytes = STANDARD
            .decode(data)
            .map_err(|error| format!("playlist media could not be decoded: {error}"))?;
        if bytes.is_empty() || bytes.len() > MAX_PLAYLIST_MEDIA_BYTES {
            return Err("playlist media must be between 1 byte and 500 MB".into());
        }
        let hash = hash.to_ascii_lowercase();
        if !hash_matches(&bytes, &hash) {
            return Err("playlist media failed its SHA-256 integrity check".into());
        }
        if let Ok(existing) = std::fs::read(&path) {
            if hash_matches(&existing, &hash) {
                return Ok(());
            }
        }
        let directory = path
            .parent()
            .ok_or_else(|| "playlist media cache path is invalid".to_string())?;
        std::fs::create_dir_all(directory)
            .map_err(|error| format!("could not create playlist media cache: {error}"))?;
        let temporary = directory.join(format!(".{}-{}.tmp", hash, std::process::id()));
        std::fs::write(&temporary, bytes)
            .map_err(|error| format!("could not write playlist media cache: {error}"))?;
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|error| format!("could not replace cached playlist media: {error}"))?;
        }
        std::fs::rename(&temporary, &path)
            .map_err(|error| format!("could not finish caching playlist media: {error}"))
    })
    .await
    .map_err(|error| format!("playlist media cache task failed: {error}"))?
}

fn attach_playlist_media(app: &AppHandle, project: &mut PlaybackProject) -> Result<(), String> {
    let mut decoded_by_hash: HashMap<String, Arc<DecodedClip>> = HashMap::new();
    for clip in &mut project.audio_clips {
        let key = clip.media_hash.to_ascii_lowercase();
        if let Some(decoded) = decoded_by_hash.get(&key) {
            clip.samples = Arc::clone(&decoded.samples);
            clip.sample_rate = decoded.sample_rate;
            clip.channels = decoded.channels;
            clip.normalization_gain = decoded.normalization_gain;
            continue;
        }
        let path = playlist_media_path(app, &key, &clip.media_ext)?;
        let decoded = openbeats_audio::decode::decode_file(&path).map_err(|error| {
            format!(
                "could not load Playlist audio clip \"{}\": {error}",
                clip.id
            )
        })?;
        let mut peak = 0.0f32;
        for sample in decoded.samples.iter() {
            peak = peak.max(sample.abs());
        }
        let normalization_gain = if peak > 0.0 {
            10.0f32.powf(-1.0 / 20.0) / peak
        } else {
            1.0
        };
        let decoded = Arc::new(DecodedClip {
            samples: Arc::new(decoded.samples),
            sample_rate: decoded.sample_rate,
            channels: decoded.channels,
            normalization_gain,
        });
        clip.samples = Arc::clone(&decoded.samples);
        clip.sample_rate = decoded.sample_rate;
        clip.channels = decoded.channels;
        clip.normalization_gain = decoded.normalization_gain;
        decoded_by_hash.insert(key, decoded);
    }

    // Frozen strips reuse the same hash-addressed cache as Playlist clips.
    for frozen in &mut project.frozen_strips {
        let key = frozen.media_hash.to_ascii_lowercase();
        if let Some(decoded) = decoded_by_hash.get(&key) {
            frozen.samples = Arc::clone(&decoded.samples);
            frozen.sample_rate = decoded.sample_rate;
            frozen.channels = decoded.channels;
            continue;
        }
        let path = playlist_media_path(app, &key, &frozen.media_ext)?;
        let decoded = openbeats_audio::decode::decode_file(&path).map_err(|error| {
            format!(
                "could not load frozen audio for strip {}: {error}",
                frozen.strip_id
            )
        })?;
        frozen.samples = Arc::new(decoded.samples);
        frozen.sample_rate = decoded.sample_rate;
        frozen.channels = decoded.channels;
        let decoded = Arc::new(DecodedClip {
            samples: Arc::clone(&frozen.samples),
            sample_rate: decoded.sample_rate,
            channels: decoded.channels,
            normalization_gain: 1.0,
        });
        decoded_by_hash.insert(key, decoded);
    }
    Ok(())
}

struct DecodedClip {
    samples: Arc<Vec<f32>>,
    sample_rate: u32,
    channels: u16,
    normalization_gain: f32,
}

/// Starts (or reuses) the CPAL stream and plays the supplied sequencer data.
#[tauri::command]
pub async fn start_playback(
    app: AppHandle,
    state: State<'_, AudioState>,
    project_data: String,
) -> Result<PlaybackStatus, String> {
    let engine_state = Arc::clone(&state.engine);
    tauri::async_runtime::spawn_blocking(move || {
        let mut project = PlaybackProject::from_json(&project_data)?;
        attach_playlist_media(&app, &mut project)?;
        #[cfg(target_os = "linux")]
        {
            project.plugin_helper = crate::plugin_commands::clap_helper_path(&app);
        }
        let mut guard = engine_state
            .lock()
            .map_err(|_| "the audio state is unavailable".to_string())?;

        if guard.is_none() {
            match NativeEngine::start() {
                Ok(engine) => *guard = Some(engine),
                Err(err) => return Err(err),
            }
        }

        let engine = guard.as_ref().ok_or("the audio engine did not start")?;
        engine.play(project)?;
        Ok(PlaybackStatus {
            playing: true,
            sample_rate: engine.sample_rate(),
            device: engine.device_name().to_string(),
            voices_ready: true,
        })
    })
    .await
    .map_err(|error| format!("native playback task failed: {error}"))?
}

/// Renders a strip's post-insert, pre-fader signal offline as a float WAV.
#[tauri::command]
pub async fn render_freeze(
    state: State<'_, AudioState>,
    project_data: String,
    strip_id: usize,
    tail_seconds: f32,
) -> Result<tauri::ipc::Response, String> {
    let sample_rate = {
        let guard = state
            .engine
            .lock()
            .map_err(|_| "the audio state is unavailable".to_string())?;
        guard
            .as_ref()
            .map(NativeEngine::sample_rate)
            .unwrap_or(openbeats_audio::DEFAULT_SAMPLE_RATE)
    };
    tauri::async_runtime::spawn_blocking(move || {
        let project = PlaybackProject::from_json(&project_data)?;
        let samples = openbeats_audio::render_strip_pre_fader(
            project,
            strip_id,
            sample_rate,
            tail_seconds.clamp(0.0, 10.0),
        )?;
        let wav = openbeats_audio::export::wav_f32_bytes(
            &samples,
            sample_rate.round().max(1.0) as u32,
            2,
        );
        Ok(tauri::ipc::Response::new(wav))
    })
    .await
    .map_err(|error| format!("freeze render task failed: {error}"))?
}

#[tauri::command]
pub fn stop_playback(state: State<'_, AudioState>) -> Result<(), String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if let Some(engine) = guard.as_ref() {
        engine.stop();
    }
    Ok(())
}

#[tauri::command]
pub fn capture_clap_plugin_states(
    state: State<'_, AudioState>,
) -> Result<Vec<CapturedPluginState>, String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    let Some(engine) = guard.as_ref() else {
        return Ok(Vec::new());
    };
    Ok(engine
        .capture_plugin_states()?
        .into_iter()
        .map(
            |(strip_id, plugin_id, state, parameters)| CapturedPluginState {
                strip_id,
                plugin_id,
                state,
                parameters,
            },
        )
        .collect())
}

#[tauri::command]
pub fn set_clap_plugin_parameter(
    state: State<'_, AudioState>,
    strip_id: usize,
    plugin_id: String,
    parameter_id: u32,
    value: f64,
) -> Result<bool, String> {
    if !value.is_finite() {
        return Err("plugin parameter value must be finite".to_string());
    }
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    let Some(engine) = guard.as_ref() else {
        return Ok(false);
    };
    engine.set_plugin_parameter(strip_id, &plugin_id, parameter_id, value)
}

#[tauri::command]
pub fn set_clap_plugin_gui(
    window: tauri::WebviewWindow,
    state: State<'_, AudioState>,
    strip_id: usize,
    plugin_id: String,
    open: bool,
) -> Result<bool, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let parent_x11 = window
        .window_handle()
        .ok()
        .and_then(|handle| match handle.as_raw() {
            RawWindowHandle::Xlib(handle) => Some(u64::from(handle.window)),
            RawWindowHandle::Xcb(handle) => Some(u64::from(handle.window.get())),
            _ => None,
        });
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    let engine = guard
        .as_ref()
        .ok_or_else(|| "start playback before opening a native CLAP editor".to_string())?;
    engine.set_plugin_gui_open(strip_id, &plugin_id, open, parent_x11)
}

#[tauri::command]
pub fn playback_state(state: State<'_, AudioState>) -> Result<EngineSnapshot, String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    Ok(guard
        .as_ref()
        .map(|engine| engine.snapshot())
        .unwrap_or_else(stopped_snapshot))
}

/// Applies the persisted audio preferences. On the first call this opens the
/// saved output with the saved latency, so the startup chime and first playback
/// do not briefly open the wrong device. Later calls rebuild once, if needed.
#[tauri::command]
pub fn configure_audio(
    state: State<'_, AudioState>,
    device: Option<String>,
    low_latency: Option<bool>,
    cue_gain: Option<f32>,
) -> Result<EngineSnapshot, String> {
    let low_latency = low_latency.unwrap_or(false);
    let cue_gain = cue_gain.unwrap_or(1.0).clamp(0.0, 2.0);
    let mut guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    let existed = guard.is_some();

    if !existed {
        let engine = match NativeEngine::start_with(device.clone(), low_latency) {
            Ok(engine) => engine,
            Err(err) if device.is_some() => {
                eprintln!(
                    "openbeats: saved output device could not be opened ({err}); using the system default"
                );
                NativeEngine::start_with(None, low_latency)?
            }
            Err(err) => return Err(err),
        };
        *guard = Some(engine);
    }

    let engine = guard
        .as_ref()
        .ok_or_else(|| "the audio engine did not start".to_string())?;
    // Send the cue level before a rebuild so the replacement callback state
    // starts with the saved value rather than a moment of full cue.
    engine.set_cue_gain(cue_gain);
    if existed {
        engine.reconfigure(device, low_latency)?;
    }
    // Let the reopen complete before the caller starts the chime or playback.
    std::thread::sleep(Duration::from_millis(350));
    Ok(engine.snapshot())
}

#[tauri::command]
pub fn native_audio_devices() -> Vec<String> {
    NativeEngine::devices()
}

/// Plays a short 440 Hz tone so "is my device working?" has an answer.
#[tauri::command]
pub fn play_test_tone(state: State<'_, AudioState>, seconds: Option<f32>) -> Result<(), String> {
    let mut guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if guard.is_none() {
        *guard = Some(NativeEngine::start()?);
    }
    if let Some(engine) = guard.as_ref() {
        // The diagnostics panel polls the callback counter for a few seconds, so
        // the tone has to outlast that window or a slow device open would be
        // blamed for silence that is really an expired tone.
        engine.test_tone(seconds.unwrap_or(1.5).clamp(0.5, 15.0));
    }
    Ok(())
}

/// Peak and RMS of what the engine actually rendered over the last `seconds`.
///
/// The meters report what the engine produced; this reports the same signal the
/// Audio Logger can recover to WAV, read off the audio thread. When a tester
/// hears nothing, this is what separates a silent graph from a silent device.
#[tauri::command]
pub fn audio_rendered_levels(
    state: State<'_, AudioState>,
    seconds: Option<f32>,
) -> Result<Option<(f32, f32)>, String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    let Some(engine) = guard.as_ref() else {
        return Ok(None);
    };
    Ok(engine.rendered_levels(seconds.unwrap_or(3.0)))
}

/// Encodes the analyzer payload: the sample rate, then interleaved stereo,
/// all as little-endian f32.
fn scope_bytes(sample_rate: f32, samples: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(4 + samples.len() * 4);
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

/// The latest rendered master audio for the analyzer, as raw bytes (see
/// `scope_bytes`). Empty when the engine has not started.
#[tauri::command]
pub fn master_scope(
    state: State<'_, AudioState>,
    seconds: Option<f32>,
) -> Result<tauri::ipc::Response, String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    let payload = guard
        .as_ref()
        .and_then(|engine| engine.recent_master(seconds.unwrap_or(0.6)))
        .map(|(rate, samples)| scope_bytes(rate, &samples))
        .unwrap_or_default();
    Ok(tauri::ipc::Response::new(payload))
}

/// Plays one instrument note outside the transport: clicking a channel in the
/// rack, or a key in the piano roll, must not depend on the sequencer.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn play_test_note(
    state: State<'_, AudioState>,
    preset: String,
    pitch: u8,
    velocity: Option<f32>,
    gain: Option<f32>,
    pan: Option<f32>,
    root: Option<u8>,
    attack: Option<f32>,
    decay: Option<f32>,
    release: Option<f32>,
    tone: Option<f32>,
    hold: Option<bool>,
) -> Result<(), String> {
    let mut guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if guard.is_none() {
        *guard = Some(NativeEngine::start()?);
    }
    let channel = PlaybackChannel {
        id: "preview".into(),
        preset,
        mixer: 0,
        gain: gain.unwrap_or(0.9).clamp(0.05, 2.0),
        pan: pan.unwrap_or(0.0).clamp(-1.0, 1.0),
        mute: false,
        solo: false,
        root: root.unwrap_or(pitch),
        attack: attack.unwrap_or(0.01),
        decay: decay.unwrap_or(0.35),
        release: release.unwrap_or(0.25),
        tone: tone.unwrap_or(0.5),
        inserts: Vec::new(),
        automation: Vec::new(),
        sample: None,
    };
    guard
        .as_ref()
        .ok_or_else(|| "the audio engine did not start".to_string())?
        // A held note (MIDI keyboard) sounds until `release_test_note`, at most 30 s.
        .preview_note(
            channel,
            pitch,
            velocity.unwrap_or(0.85),
            if hold.unwrap_or(false) { 30.0 } else { 0.6 },
        );
    Ok(())
}

/// Releases held audition notes of one pitch (MIDI note-off).
#[tauri::command]
pub fn release_test_note(state: State<'_, AudioState>, pitch: u8) -> Result<(), String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if let Some(engine) = guard.as_ref() {
        engine.release_preview(pitch);
    }
    Ok(())
}

/// Plays one metronome click immediately, even with the transport stopped.
#[tauri::command]
pub fn play_metronome(state: State<'_, AudioState>, accent: Option<bool>) -> Result<(), String> {
    let mut guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if guard.is_none() {
        *guard = Some(NativeEngine::start()?);
    }
    guard
        .as_ref()
        .ok_or_else(|| "the audio engine did not start".to_string())?
        .click(accent.unwrap_or(false));
    Ok(())
}

/// Moves the native playhead without stopping and restarting the stream.
#[tauri::command]
pub fn set_playhead_position(state: State<'_, AudioState>, step: u32) -> Result<(), String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if let Some(engine) = guard.as_ref() {
        engine.seek(step)?;
    }
    Ok(())
}

/// Writes the last `seconds` of master output to a WAV file for recovery.
#[tauri::command]
pub fn recover_audio_log(
    app: AppHandle,
    state: State<'_, AudioState>,
    seconds: f32,
) -> Result<Option<RecoveredLog>, String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    let Some(engine) = guard.as_ref() else {
        return Ok(None);
    };
    let logger = engine
        .logger()
        .ok_or_else(|| "the audio stream is not open yet".to_string())?;
    let log = logger
        .lock()
        .map_err(|_| "the audio logger is unavailable".to_string())?;
    if log.available_frames() == 0 {
        return Ok(None);
    }

    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {dir:?}: {e}"))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("recovered-{stamp}.wav"));
    let frames = log
        .write_wav(seconds, &path)
        .map_err(|e| format!("could not write the recovered audio: {e}"))?;
    if frames == 0 {
        return Ok(None);
    }
    Ok(Some(RecoveredLog {
        path: path.display().to_string(),
        frames,
        seconds: frames as f32 / log.sample_rate(),
        sample_rate: log.sample_rate(),
    }))
}

/// Chord name for the pitches under the piano-roll cursor.
#[tauri::command]
pub fn detect_chord(pitches: Vec<u8>) -> Option<Chord> {
    chord_for(&pitches)
}

/// Local natural-language command parsing; no network involved.
#[tauri::command]
pub fn parse_native_command(text: String) -> Option<ParsedCommand> {
    parse_command(&text)
}

/// A piano-roll note name, e.g. 60 → "C4".
#[derive(Serialize)]
pub struct NamedNote {
    pub pitch: u8,
    pub name: String,
}

/// Names for a set of pitches, for the piano-roll key labels.
#[tauri::command]
pub fn pitch_names(pitches: Vec<u8>) -> Vec<NamedNote> {
    pitches
        .into_iter()
        .map(|pitch| NamedNote {
            pitch,
            name: note_name(pitch),
        })
        .collect()
}

/// Diatonic chords of a key, the local equivalent of the chord panel suggestions.
#[tauri::command]
pub fn chord_suggestions(root: u8, minor: bool) -> Vec<String> {
    suggest_progression(root, minor)
}

/// Chord Stamp: notes for a chord, ready to insert into a pattern.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn stamp_chord(
    root: u8,
    quality: String,
    inversion: u8,
    octave: u8,
    start: f32,
    len: f32,
    vel: f32,
) -> Vec<ToolNote> {
    chord_stamp(root, &quality, inversion, octave, start, len, vel)
}

/// Piano-roll key labels: custom names with scientific defaults filled in.
#[tauri::command]
pub fn key_labels(labels: KeyLabels, pitches: Vec<u8>) -> Vec<(u8, String)> {
    labels.labelled(&pitches)
}

/// Gain multipliers that normalise clip peaks individually or as a selection.
#[tauri::command]
pub fn normalise_clip_gains(peaks: Vec<f32>, as_group: bool) -> Vec<f32> {
    normalize_gains(&peaks, as_group)
}

/// The mixed output for every strip plus the master.
#[derive(Serialize)]
pub struct MixerRender {
    pub outputs: Vec<[f32; 2]>,
    pub master: [f32; 2],
}

/// Resolves mixer routing to a mixing order, rejecting cycles.
#[tauri::command]
pub fn mixer_order(strips: Vec<MixerStrip>) -> Result<Vec<usize>, String> {
    MixerGraph::new(strips)
        .order()
        .map_err(|err: MixError| err.to_string())
}

/// Mixes one frame per strip, honouring sends, mute, solo and routing.
#[tauri::command]
pub fn mixer_render(strips: Vec<MixerStrip>, inputs: Vec<[f32; 2]>) -> Result<MixerRender, String> {
    let graph = MixerGraph::new(strips);
    let frames: Vec<(f32, f32)> = inputs.iter().map(|frame| (frame[0], frame[1])).collect();
    let (outputs, master) = graph.render(&frames).map_err(|err| err.to_string())?;
    Ok(MixerRender {
        outputs: outputs.iter().map(|(l, r)| [*l, *r]).collect(),
        master: [master.0, master.1],
    })
}

/// Reads an automation lane at a position in 16th steps.
#[tauri::command]
pub fn automation_value(lane: AutomationLane, time: f32) -> f32 {
    lane.value_at(time)
}

/// Samples an automation lane once per step.
#[tauri::command]
pub fn automation_sample(lane: AutomationLane, steps: u32) -> Vec<f32> {
    lane.sample_steps(steps)
}

/// Every automated parameter's value at `time`, keyed by target name.
#[tauri::command]
pub fn automation_apply(set: AutomationSet, time: f32) -> std::collections::BTreeMap<String, f32> {
    let mut values = std::collections::BTreeMap::new();
    set.apply(time, &mut values);
    values
}

/// Piano-roll Strum tool.
#[tauri::command]
pub fn strum_notes(notes: Vec<ToolNote>, start: f32, tension: f32, velocity: f32) -> Vec<ToolNote> {
    strum(
        &notes,
        StrumOptions {
            start,
            tension,
            velocity,
        },
    )
}

/// Piano-roll Arpeggiator tool.
#[tauri::command]
pub fn arpeggiate_notes(
    notes: Vec<ToolNote>,
    mode: ArpMode,
    rate: f32,
    octaves: u8,
) -> Vec<ToolNote> {
    arpeggiate(&notes, mode, rate, octaves)
}

/// Piano-roll Flam tool.
#[tauri::command]
pub fn flam_notes(
    notes: Vec<ToolNote>,
    offset: f32,
    repeats: u8,
    velocity_decay: f32,
) -> Vec<ToolNote> {
    flam(&notes, offset, repeats, velocity_decay)
}

/// Pitches of a scale, for piano-roll highlighting.
#[tauri::command]
pub fn scale_notes(root: u8, scale: Scale, octaves: u8) -> Vec<u8> {
    scale_pitches(root, scale, octaves)
}

/// Snaps a pitch into the given scale.
#[tauri::command]
pub fn snap_note_to_scale(pitch: u8, root: u8, scale: Scale) -> u8 {
    snap_to_scale(pitch, root, scale)
}

/// Splits a playlist clip in two at `at` steps.
#[tauri::command]
pub fn slice_clip(start: f32, len: f32, at: f32) -> Option<(ClipSpan, ClipSpan)> {
    slice_span(ClipSpan::new(start, len), at)
}

/// Chops a playlist clip into `pieces` equal parts.
#[tauri::command]
pub fn chop_clip(start: f32, len: f32, pieces: u32) -> Vec<ClipSpan> {
    chop_span(ClipSpan::new(start, len), pieces)
}

/// Quantizes a clip start to the nearest grid line.
#[tauri::command]
pub fn quantize_clip_start(start: f32, grid: f32) -> f32 {
    quantize_start(start, grid)
}

/// Evaluation order of a modular effect graph, rejecting cycles.
#[tauri::command]
pub fn effect_graph_order(graph: ModularGraph) -> Result<Vec<usize>, String> {
    graph.order().map_err(|err| err.to_string())
}

/// Renders samples through a modular effect graph.
#[tauri::command]
pub fn render_effect_graph(
    mut graph: ModularGraph,
    input: Vec<f32>,
    sample_rate: f32,
) -> Result<Vec<f32>, String> {
    let mut out = Vec::with_capacity(input.len());
    for sample in input {
        out.push(
            graph
                .process(sample, sample_rate)
                .map_err(|e| e.to_string())?,
        );
    }
    Ok(out)
}

/* ------------------------------------------------------------------ *
 * Device selection, low latency and cue routing (native builds)
 * ------------------------------------------------------------------ */

/// Every input and output device CPAL reports, for the Audio settings tab.
#[tauri::command]
pub fn get_audio_devices() -> AudioDevices {
    list_devices()
}

/// Rebuilds the stream on `device` (or the platform preference when null).
#[tauri::command]
pub fn select_audio_device(
    state: State<'_, AudioState>,
    device: Option<String>,
) -> Result<EngineSnapshot, String> {
    let mut guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if guard.is_none() {
        *guard = Some(NativeEngine::start_with(device, false)?);
    } else if let Some(engine) = guard.as_mut() {
        engine.select_device(device)?;
    }
    // The stream is rebuilt on the audio thread; give it a moment so the caller
    // gets the new device name and latency rather than the old snapshot.
    std::thread::sleep(std::time::Duration::from_millis(300));
    Ok(guard
        .as_ref()
        .map(|engine| engine.snapshot())
        .unwrap_or_else(stopped_snapshot))
}

/// Reopens the stream with the device minimum buffer (`true`) or its default.
#[tauri::command]
pub fn set_low_latency(
    state: State<'_, AudioState>,
    enabled: bool,
) -> Result<EngineSnapshot, String> {
    let mut guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if guard.is_none() {
        *guard = Some(NativeEngine::start_with(None, enabled)?);
    } else if let Some(engine) = guard.as_mut() {
        engine.set_low_latency(enabled)?;
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    Ok(guard
        .as_ref()
        .map(|engine| engine.snapshot())
        .unwrap_or_else(stopped_snapshot))
}

/// Level of the cue bus written to outputs 3/4.
#[tauri::command]
pub fn set_master_gain(state: State<'_, AudioState>, gain: f32) -> Result<(), String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if let Some(engine) = guard.as_ref() {
        engine.set_master_gain(gain);
    }
    Ok(())
}

#[tauri::command]
pub fn set_cue_gain(state: State<'_, AudioState>, gain: f32) -> Result<(), String> {
    let guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if let Some(engine) = guard.as_ref() {
        engine.set_cue_gain(gain);
    }
    Ok(())
}

/// Current engine snapshot without touching the transport.
#[tauri::command]
pub fn audio_engine_info(state: State<'_, AudioState>) -> EngineSnapshot {
    state
        .engine
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|engine| engine.snapshot()))
        .unwrap_or_else(stopped_snapshot)
}

/* ------------------------------------------------------------------ *
 * Smart workflow and composition
 * ------------------------------------------------------------------ */

fn groove_for(id: &str) -> Groove {
    match id.to_lowercase().as_str() {
        "laid_back" | "laidback" | "laid-back" => Groove::laid_back(),
        "pushed" | "push" => Groove::pushed(),
        "shuffle" | "swing" => Groove::shuffle(),
        _ => Groove::straight(),
    }
}

/// Groove-aware humanise: the same notes and groove always give the same result.
#[tauri::command]
pub fn humanize_notes(notes: Vec<ToolNote>, groove: String, amount: f32) -> Vec<ToolNote> {
    humanize(&notes, &groove_for(&groove), amount)
}

/// Fader gains that leave the requested headroom (-6 dBFS by default).
#[tauri::command]
pub fn auto_gain_gains(peaks: Vec<f32>, headroom_db: Option<f32>) -> Vec<f32> {
    auto_gain_staging(&peaks, headroom_db.unwrap_or(-6.0))
}

/// Clipping, unused channels, missing samples and heavy plugins.
#[tauri::command]
pub fn project_health(project: ProjectHealth) -> Vec<HealthIssue> {
    health_check(&project)
}

/// Rule-based melody generation; the same seed reproduces the same take.
#[tauri::command]
pub fn generate_melody(options: MelodyOptions) -> Vec<ToolNote> {
    melody_mod::generate(&options)
}

/// BPM from tap times in milliseconds.
#[tauri::command]
pub fn tap_tempo_from_taps(taps_ms: Vec<u64>) -> Option<f32> {
    tap_tempo(&taps_ms)
}

/// Renders the held-note arpeggiator into a note pattern.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn arp_pattern(
    notes: Vec<ToolNote>,
    bpm: f32,
    mode: ArpMode,
    rate_steps: f32,
    octaves: u8,
    gate: f32,
    steps: u32,
) -> Vec<ToolNote> {
    if notes.is_empty() || steps == 0 {
        return Vec::new();
    }
    let bpm = bpm.clamp(20.0, 300.0);
    let mut arp = Arpeggiator::new(48_000.0, bpm);
    arp.mode = mode;
    arp.rate_steps = rate_steps.clamp(0.25, 4.0);
    arp.octaves = octaves.max(1);
    arp.gate = gate.clamp(0.05, 1.0);
    for note in &notes {
        arp.note_on(note.pitch);
    }
    let frames_per_step = ((60.0 / bpm / 4.0) * 48_000.0 * arp.rate_steps).max(1.0) as usize;

    let mut out = Vec::new();
    let mut open: Option<(u8, f32)> = None;
    for step in 0..steps {
        for event in arp.advance(frames_per_step) {
            match event {
                ArpEvent::NoteOn(pitch) => {
                    if let Some((previous, start)) = open.take() {
                        out.push(ToolNote::new(
                            previous,
                            start,
                            (step as f32 - start).max(0.25),
                            0.9,
                        ));
                    }
                    open = Some((pitch, step as f32));
                }
                ArpEvent::NoteOff(_) => {
                    if let Some((pitch, start)) = open.take() {
                        out.push(ToolNote::new(
                            pitch,
                            start,
                            (step as f32 - start).max(0.25),
                            0.9,
                        ));
                    }
                }
            }
        }
    }
    if let Some((pitch, start)) = open {
        out.push(ToolNote::new(pitch, start, 0.5, 0.9));
    }
    out
}

/// Magnitudes per frequency band for the spectrum display.
#[tauri::command]
pub fn spectrum_bands(samples: Vec<f32>, sample_rate: f32, bands: Option<Vec<f32>>) -> Vec<f32> {
    let edges = bands.unwrap_or_else(|| {
        vec![
            20.0, 60.0, 120.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0, 20_000.0,
        ]
    });
    let mut analyzer = SpectralAnalyzer::new(2048);
    analyzer.bands(&samples, &edges, sample_rate)
}

/// CSS custom properties for a theme file, validated in Rust.
#[derive(Serialize)]
pub struct ThemeVariables {
    pub name: String,
    pub variables: Vec<(String, String)>,
    pub css: String,
}

/// Parses a JSON theme into `--variable` pairs the UI applies to the document.
#[tauri::command]
pub fn parse_theme(json: String) -> Result<ThemeVariables, String> {
    let parsed = css_variables(&json)?;
    Ok(ThemeVariables {
        name: parsed.name.clone(),
        css: parsed.stylesheet(),
        variables: parsed.variables,
    })
}

/// Plays the bundled startup chime through the main output stream.
#[tauri::command]
pub fn play_chime(state: State<'_, AudioState>) -> Result<(), String> {
    let mut guard = state
        .engine
        .lock()
        .map_err(|_| "the audio state is unavailable".to_string())?;
    if guard.is_none() {
        *guard = Some(NativeEngine::start()?);
    }
    guard
        .as_ref()
        .ok_or_else(|| "the audio engine did not start".to_string())?
        .chime()
}

#[cfg(test)]
mod scope_tests {
    use super::scope_bytes;

    #[test]
    fn scope_payload_is_rate_then_samples() {
        let bytes = scope_bytes(48_000.0, &[0.5, -0.25]);
        assert_eq!(bytes.len(), 12);
        assert_eq!(f32::from_le_bytes(bytes[0..4].try_into().unwrap()), 48_000.0);
        assert_eq!(f32::from_le_bytes(bytes[8..12].try_into().unwrap()), -0.25);
    }
}
