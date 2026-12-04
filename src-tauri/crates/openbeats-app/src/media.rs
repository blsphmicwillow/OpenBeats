//! Playlist media: the hash-addressed cache that audio clips and frozen strips
//! play from. It is the same folder the Tauri app uses
//! (`<app data>/studio.openbeats.app/playlist-media/<sha256>.<ext>`), so both
//! front ends find each other's imports.

use openbeats_audio::sequencer::PlaybackProject;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const EXTENSIONS: [&str; 9] = [
    "wav", "mp3", "ogg", "oga", "flac", "m4a", "aac", "aif", "aiff",
];

/// Ticks per 16th step and per quarter note (`audioClip.ts`).
pub const TICKS_PER_STEP: f64 = 120.0;
pub const TICKS_PER_BEAT: f64 = 480.0;

/// `<app data>/studio.openbeats.app`, matching Tauri's `app_data_dir`.
pub fn app_data_dir() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|h| h.join(".local/share")))
    };
    base.map(|b| b.join("studio.openbeats.app"))
}

pub fn media_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("OPENBEATS_MEDIA_DIR") {
        return Ok(PathBuf::from(dir));
    }
    app_data_dir()
        .map(|d| d.join("playlist-media"))
        .ok_or_else(|| "could not locate the app data directory".into())
}

/// The cache extension for a file name and MIME type (`playlistMediaExtension`).
pub fn extension(name: &str, mime: &str) -> Result<String, String> {
    let suffix = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if name.contains('.') && EXTENSIONS.contains(&suffix.as_str()) {
        return Ok(suffix);
    }
    let by_mime = match mime.to_ascii_lowercase().as_str() {
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/wav" | "audio/wave" | "audio/x-wav" => "wav",
        "audio/ogg" => "ogg",
        "audio/flac" => "flac",
        "audio/aiff" | "audio/x-aiff" => "aiff",
        "audio/mp4" => "m4a",
        "audio/aac" => "aac",
        _ => {
            return Err(format!(
                "Native playback does not support the media format “{}”.",
                if mime.is_empty() { name } else { mime }
            ))
        }
    };
    Ok(by_mime.into())
}

pub fn mime_for(ext: &str) -> &'static str {
    match ext {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "aif" | "aiff" => "audio/aiff",
        _ => "application/octet-stream",
    }
}

pub fn path_for(hash: &str, ext: &str) -> Result<PathBuf, String> {
    let hash = hash.to_ascii_lowercase();
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("playlist media hash is invalid".into());
    }
    let ext = ext.to_ascii_lowercase();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err("playlist media format is not supported".into());
    }
    Ok(media_dir()?.join(format!("{hash}.{ext}")))
}

/// A file copied into the cache.
#[derive(Clone, Debug)]
pub struct Imported {
    /// The `media_ref` object stored on clips.
    pub media_ref: Value,
    pub seconds: f64,
    pub name: String,
}

/// Hashes, caches and decodes an audio file (to learn its length).
pub fn import(path: &Path) -> Result<Imported, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("audio")
        .to_string();
    let bytes = std::fs::read(path).map_err(|e| format!("could not read {name}: {e}"))?;
    import_bytes(&name, bytes)
}

/// Caches in-memory audio (a recorded take, say) as if it were a file.
pub fn import_bytes(name: &str, bytes: Vec<u8>) -> Result<Imported, String> {
    let name = name.to_string();
    let ext = extension(&name, "")?;
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let target = path_for(&hash, &ext)?;
    if !target.exists() {
        let dir = target
            .parent()
            .ok_or("playlist media cache path is invalid")?;
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("could not create playlist media cache: {e}"))?;
        let tmp = dir.join(format!(".{hash}-{}.tmp", std::process::id()));
        std::fs::write(&tmp, &bytes)
            .map_err(|e| format!("could not write playlist media cache: {e}"))?;
        std::fs::rename(&tmp, &target)
            .map_err(|e| format!("could not finish caching playlist media: {e}"))?;
    }
    let decoded = decoded(&hash, &ext)?;
    let seconds = decoded.samples.len() as f64
        / decoded.channels.max(1) as f64
        / decoded.sample_rate.max(1) as f64;
    Ok(Imported {
        media_ref: json!({
            "path": format!("native://playlist-media/{hash}.{ext}"),
            "hash": hash,
            "mime": mime_for(&ext),
            "bytes": bytes.len(),
            "name": name,
        }),
        seconds,
        name,
    })
}

/// Decoded PCM, shared between every clip that uses the same file.
pub struct Decoded {
    pub samples: Arc<Vec<f32>>,
    pub sample_rate: u32,
    pub channels: u16,
    pub normalization_gain: f32,
}

fn cache() -> &'static Mutex<HashMap<String, Arc<Decoded>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Decoded>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Decodes cached media once per run; later calls reuse the PCM.
pub fn decoded(hash: &str, ext: &str) -> Result<Arc<Decoded>, String> {
    let key = hash.to_ascii_lowercase();
    if let Some(hit) = cache()
        .lock()
        .map_err(|_| "media cache poisoned")?
        .get(&key)
    {
        return Ok(hit.clone());
    }
    let path = path_for(&key, ext)?;
    let audio = openbeats_audio::decode::decode_file(&path)?;
    let peak = audio.samples.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    // Peak-normalize target of -1 dBFS, as the Tauri shell does.
    let normalization_gain = if peak > 0.0 {
        10f32.powf(-1.0 / 20.0) / peak
    } else {
        1.0
    };
    let entry = Arc::new(Decoded {
        samples: Arc::new(audio.samples),
        sample_rate: audio.sample_rate,
        channels: audio.channels,
        normalization_gain,
    });
    cache()
        .lock()
        .map_err(|_| "media cache poisoned")?
        .insert(key, entry.clone());
    Ok(entry)
}

/// Attaches decoded PCM to a playback request's audio clips and frozen strips.
pub fn attach(project: &mut PlaybackProject) -> Result<(), String> {
    for clip in &mut project.audio_clips {
        let d = decoded(&clip.media_hash, &clip.media_ext)
            .map_err(|e| format!("could not load Playlist audio clip \"{}\": {e}", clip.id))?;
        clip.samples = d.samples.clone();
        clip.sample_rate = d.sample_rate;
        clip.channels = d.channels;
        clip.normalization_gain = d.normalization_gain;
    }
    for frozen in &mut project.frozen_strips {
        let d = decoded(&frozen.media_hash, &frozen.media_ext).map_err(|e| {
            format!(
                "could not load frozen audio for strip {}: {e}",
                frozen.strip_id
            )
        })?;
        frozen.samples = d.samples.clone();
        frozen.sample_rate = d.sample_rate;
        frozen.channels = d.channels;
    }
    Ok(())
}

/// Decoded audio for a `sample` channel, from its stored `media_ref`.
pub fn sample_data(media_ref: &Value) -> Option<Arc<openbeats_audio::synth::SampleData>> {
    let hash = media_ref["hash"].as_str()?;
    let ext = media_ref["path"]
        .as_str()
        .and_then(|p| p.rsplit_once('.'))
        .map(|(_, e)| e)
        .unwrap_or("wav");
    let d = decoded(hash, ext).ok()?;
    Some(Arc::new(openbeats_audio::synth::SampleData {
        samples: d.samples.clone(),
        channels: d.channels as usize,
        sample_rate: d.sample_rate as f32,
    }))
}

/// Caches a recorded take (interleaved PCM) as a 24-bit WAV.
pub fn import_take(
    samples: &[f32],
    sample_rate: u32,
    channels: u16,
    name: &str,
) -> Result<Imported, String> {
    if samples.is_empty() {
        return Err("nothing was captured".into());
    }
    let bytes = openbeats_audio::export::wav_bytes(samples, sample_rate, channels.max(1), 24);
    import_bytes(&format!("{name}.wav"), bytes)
}

/// Frames per bucket at the finest overview level.
const OVERVIEW_BASE: usize = 64;

/// A waveform overview: peak levels at doubling bucket sizes, so a clip draws
/// from the level that matches its zoom instead of re-scanning the samples.
#[derive(Debug, Clone)]
pub struct Overview {
    /// `levels[k]` holds one peak per `OVERVIEW_BASE << k` frames.
    pub levels: Vec<Vec<f32>>,
    pub sample_rate: u32,
    pub frames: usize,
}

impl Overview {
    pub fn build(samples: &[f32], channels: u16, sample_rate: u32) -> Self {
        let ch = channels.max(1) as usize;
        let frames = samples.len() / ch;
        let base: Vec<f32> = samples
            .chunks(OVERVIEW_BASE * ch)
            .map(|c| c.iter().fold(0.0f32, |p, s| p.max(s.abs())))
            .collect();
        let mut levels = vec![base];
        while levels.last().is_some_and(|l| l.len() > 1) {
            let next = levels
                .last()
                .unwrap()
                .chunks(2)
                .map(|p| p.iter().copied().fold(0.0, f32::max))
                .collect();
            levels.push(next);
        }
        Self {
            levels,
            sample_rate: sample_rate.max(1),
            frames,
        }
    }

    pub fn duration(&self) -> f64 {
        self.frames as f64 / self.sample_rate as f64
    }

    /// Loudest |sample| between two source times in seconds (clamped to the file).
    pub fn peak(&self, from: f64, to: f64) -> f32 {
        let (a, b) = (from.min(to), from.max(to));
        let fa = (a * self.sample_rate as f64).max(0.0) as usize;
        let fb = ((b * self.sample_rate as f64).ceil() as usize).min(self.frames);
        if fb <= fa {
            return 0.0;
        }
        // The coarsest level with at least 16 buckets across the span, so the
        // edge buckets reach at most a sixteenth past it.
        let span = fb - fa;
        let mut k = 0;
        while k + 1 < self.levels.len() && (OVERVIEW_BASE << (k + 1)) * 16 <= span {
            k += 1;
        }
        let size = OVERVIEW_BASE << k;
        let level = &self.levels[k];
        let (i, j) = (fa / size, fb.div_ceil(size).min(level.len()));
        level[i..j.max(i + 1).min(level.len())]
            .iter()
            .copied()
            .fold(0.0, f32::max)
    }
}

/// The overview for cached media, built from the decoded PCM.
pub fn overview(hash: &str, ext: &str) -> Option<Overview> {
    let d = decoded(hash, ext).ok()?;
    Some(Overview::build(&d.samples, d.channels, d.sample_rate))
}
