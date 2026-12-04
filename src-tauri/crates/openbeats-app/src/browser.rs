//! Sample browser: audio files under the folders the user adds.

use std::path::{Path, PathBuf};

const AUDIO: [&str; 7] = ["wav", "mp3", "flac", "ogg", "aif", "aiff", "m4a"];
/// Enough for big libraries without stalling a scan on a whole disk.
pub const LIMIT: usize = 20_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    /// The folder relative to the library root it was found under.
    pub folder: String,
}

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO.contains(&e.to_ascii_lowercase().as_str()))
}

/// Every audio file under the roots, depth-first, sorted by folder then name.
/// Hidden files and folders are skipped.
pub fn scan(roots: &[PathBuf]) -> Vec<Entry> {
    let mut out = Vec::new();
    for root in roots {
        let label = root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(read) = std::fs::read_dir(&dir) else {
                continue;
            };
            for item in read.flatten() {
                let path = item.path();
                let name = item.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                let Ok(kind) = item.file_type() else { continue };
                if kind.is_dir() {
                    stack.push(path);
                } else if is_audio(&path) && out.len() < LIMIT {
                    let rel = dir
                        .strip_prefix(root)
                        .unwrap_or(&dir)
                        .to_string_lossy()
                        .into_owned();
                    let folder = if rel.is_empty() {
                        label.clone()
                    } else {
                        format!("{label}/{rel}")
                    };
                    out.push(Entry { path, name, folder });
                }
            }
        }
    }
    out.sort_by(|a, b| {
        a.folder
            .cmp(&b.folder)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

/// Entries whose name or folder contains every word of the query.
pub fn filter<'a>(entries: &'a [Entry], query: &str) -> Vec<&'a Entry> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    entries
        .iter()
        .filter(|e| {
            let hay = format!("{} {}", e.folder, e.name).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .collect()
}

/// Unpacks the audio files of a `.zip` sample pack into `dest/<zip name>`
/// (folders inside the zip are kept) and returns that folder. Entries whose
/// names would escape the folder are skipped.
pub fn extract_pack(zip_path: &Path, dest: &Path) -> Result<PathBuf, String> {
    let file = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("not a zip file: {e}"))?;
    let stem = zip_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "pack".into());
    let root = dest.join(&stem);
    let mut count = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        if entry.is_dir() || !is_audio(&rel) {
            continue;
        }
        let out = root.join(rel);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut f = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
        count += 1;
    }
    if count == 0 {
        return Err("the zip has no audio files".into());
    }
    Ok(root)
}
