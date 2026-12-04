//! Portable projects ("Collect & Save", `src/lib/projectBundle.ts`): one
//! `.obeatspack` ZIP holding the project and every piece of media it uses,
//! in the web app's layout, so either app opens the other's bundles:
//!
//!   manifest.json            what is inside
//!   project.json             the same document a .obeats file holds
//!   media/<hash>.<ext>       audio-clip and frozen-strip media, by SHA-256
//!   samples/<id>.wav         one-shot samples loaded on channels

use crate::media;
use crate::model::{Project, ProjectFile};
use serde_json::{json, Value};
use std::io::{Cursor, Read, Write};
use std::path::Path;

pub const EXTENSION: &str = "obeatspack";

/// Every media reference the project uses: audio clips and frozen strips,
/// once per hash.
pub fn media_refs(project: &Project) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let strips = project
        .strips
        .iter()
        .map(|s| s.extra.get("frozen").map(|f| &f["media_ref"]));
    for r in project
        .audio_clips
        .iter()
        .map(|c| Some(&c["media_ref"]))
        .chain(strips)
        .flatten()
    {
        if let Some(hash) = r["hash"].as_str().filter(|h| !h.is_empty()) {
            if !out.iter().any(|o| o["hash"] == hash) {
                out.push(r.clone());
            }
        }
    }
    out
}

fn ext_of(r: &Value) -> Option<String> {
    media::extension(
        r["name"].as_str().unwrap_or(""),
        r["mime"].as_str().unwrap_or(""),
    )
    .ok()
}

/// The cached file of a media reference, if this computer has it.
fn cached(r: &Value) -> Option<std::path::PathBuf> {
    let path = media::path_for(r["hash"].as_str()?, &ext_of(r)?).ok()?;
    path.exists().then_some(path)
}

/// Media the project points at that this computer does not have.
pub fn missing_media(project: &Project) -> Vec<Value> {
    media_refs(project)
        .into_iter()
        .filter(|r| cached(r).is_none())
        .collect()
}

pub struct Built {
    pub zip: Vec<u8>,
    pub media: usize,
    pub samples: usize,
    /// Names of media or samples that could not be collected.
    pub missing: Vec<String>,
}

pub fn build(project: &Project) -> Result<Built, String> {
    let mut manifest =
        json!({"format": "openbeats-bundle", "version": 1, "media": [], "samples": []});
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut missing = Vec::new();
    for r in media_refs(project) {
        let hash = r["hash"].as_str().unwrap_or_default().to_ascii_lowercase();
        let name = r["name"].as_str().unwrap_or_default().to_string();
        let Some(bytes) = cached(&r).and_then(|p| std::fs::read(p).ok()) else {
            missing.push(if name.is_empty() {
                hash.chars().take(12).collect()
            } else {
                name
            });
            continue;
        };
        let file = format!(
            "media/{hash}.{}",
            ext_of(&r).unwrap_or_else(|| "bin".into())
        );
        manifest["media"].as_array_mut().unwrap().push(
            json!({"file": file, "hash": hash, "name": name, "mime": r["mime"].as_str().unwrap_or("")}),
        );
        files.push((file, bytes));
    }
    let mut seen = Vec::new();
    for ch in &project.channels {
        let Some(sample) = ch.extra.get("sample") else {
            continue;
        };
        let Some(id) = sample["id"].as_str() else {
            continue;
        };
        if seen.iter().any(|s| s == id) {
            continue;
        }
        seen.push(id.to_string());
        let name = sample["name"].as_str().unwrap_or(id).to_string();
        let Some(data) = media::sample_data(&sample["media_ref"]) else {
            missing.push(name);
            continue;
        };
        let file = format!("samples/{id}.wav");
        let wav = openbeats_audio::export::wav_f32_bytes(
            &data.samples,
            data.sample_rate as u32,
            data.channels as u16,
        );
        manifest["samples"]
            .as_array_mut()
            .unwrap()
            .push(json!({"file": file, "id": id, "name": name}));
        files.push((file, wav));
    }
    let doc = ProjectFile::new(project.clone()).to_text();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let manifest_text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    let all = [
        ("manifest.json".to_string(), manifest_text.into_bytes()),
        ("project.json".to_string(), doc.into_bytes()),
    ]
    .into_iter()
    .chain(files);
    for (name, bytes) in all {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    let zip = zip.finish().map_err(|e| e.to_string())?.into_inner();
    Ok(Built {
        zip,
        media: manifest["media"].as_array().map_or(0, Vec::len),
        samples: manifest["samples"].as_array().map_or(0, Vec::len),
        missing,
    })
}

pub fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

/// Opens a bundle: media goes into this computer's cache under its own hash
/// (a file whose bytes do not match the recorded hash is left out, to be
/// relinked) and channel samples are cached and attached. Returns the
/// project and how many media files were collected.
pub fn open(bytes: &[u8]) -> Result<(Project, usize), String> {
    const NOT: &str = "this is not an OpenBeats project bundle";
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| NOT)?;
    let mut read = |name: &str| -> Option<Vec<u8>> {
        let mut f = archive.by_name(name).ok()?;
        let mut out = Vec::new();
        f.read_to_end(&mut out).ok()?;
        Some(out)
    };
    let manifest: Value = read("manifest.json")
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or(NOT)?;
    if manifest["format"] != "openbeats-bundle" {
        return Err(NOT.into());
    }
    let text = read("project.json").ok_or(NOT)?;
    let mut project = ProjectFile::parse(&String::from_utf8_lossy(&text))?.project;
    let mut collected = 0;
    for entry in manifest["media"].as_array().into_iter().flatten() {
        let (Some(file), Some(hash)) = (entry["file"].as_str(), entry["hash"].as_str()) else {
            continue;
        };
        let Some(data) = read(file) else { continue };
        let name = entry["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or(file);
        let name = if Path::new(name).extension().is_some() {
            name.to_string()
        } else {
            file.to_string()
        };
        if let Ok(imported) = media::import_bytes(&name, data) {
            if imported.media_ref["hash"].as_str() == Some(&hash.to_ascii_lowercase()) {
                collected += 1;
            }
        }
    }
    for entry in manifest["samples"].as_array().into_iter().flatten() {
        let (Some(file), Some(id)) = (entry["file"].as_str(), entry["id"].as_str()) else {
            continue;
        };
        let Some(data) = read(file) else { continue };
        let name = format!(
            "{}.wav",
            entry["name"]
                .as_str()
                .unwrap_or(id)
                .trim_end_matches(".wav")
        );
        let Ok(imported) = media::import_bytes(&name, data) else {
            continue;
        };
        for ch in &mut project.channels {
            if let Some(sample) = ch.extra.get_mut("sample").filter(|s| s["id"] == id) {
                sample["media_ref"] = imported.media_ref.clone();
            }
        }
        collected += 1;
    }
    Ok((project, collected))
}

/// Relink: points missing media at chosen files matched by file name
/// (ignoring case and folders). Returns how many were relinked.
pub fn relink(project: &mut Project, files: &[std::path::PathBuf]) -> usize {
    let base = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    let mut replaced: Vec<(String, Value)> = Vec::new();
    for r in missing_media(project) {
        let want = base(r["name"].as_str().unwrap_or(""));
        let Some(path) = files.iter().find(|p| base(&p.to_string_lossy()) == want) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let name = r["name"].as_str().unwrap_or("audio.wav");
        if let Ok(imported) = media::import_bytes(name, bytes) {
            replaced.push((
                r["hash"].as_str().unwrap_or_default().to_string(),
                imported.media_ref,
            ));
        }
    }
    for (hash, new) in &replaced {
        for clip in &mut project.audio_clips {
            if clip["media_ref"]["hash"] == hash.as_str() {
                clip["media_ref"] = new.clone();
            }
        }
        for strip in &mut project.strips {
            if let Some(f) = strip
                .extra
                .get_mut("frozen")
                .filter(|f| f["media_ref"]["hash"] == hash.as_str())
            {
                f["media_ref"] = new.clone();
            }
        }
    }
    replaced.len()
}
