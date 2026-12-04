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
                    // Always `/`-separated, so folders read the same everywhere.
                    let rel = dir
                        .strip_prefix(root)
                        .unwrap_or(&dir)
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/");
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

/// Imports a sample pack the way the Tauri app does (`import_pack`): a .zip
/// is checked and extracted into `packs_dir`, a folder is scanned in place.
/// Returns the pack and the report the Pack import dialog shows.
pub fn import_pack(
    source: &Path,
    packs_dir: &Path,
) -> Result<openbeats_audio::packs::PackImport, String> {
    use openbeats_audio::packs;
    let source = std::fs::canonicalize(source)
        .map_err(|e| format!("could not resolve {}: {e}", source.display()))?;
    let budget = packs::DEFAULT_TOTAL_BYTES;
    let (root, managed, archive_bytes, extraction) = if source.is_file() {
        let is_zip = source
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        if !is_zip {
            return Err("choose a folder or a .zip sample pack".into());
        }
        let archive_bytes = std::fs::metadata(&source).map(|m| m.len()).unwrap_or(0);
        let stem = source
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Pack".into());
        std::fs::create_dir_all(packs_dir).map_err(|e| e.to_string())?;
        let staging = packs_dir.join(format!(
            ".import-{}-{}",
            std::process::id(),
            crate::model::uid("x")
        ));
        std::fs::create_dir_all(&staging)
            .map_err(|e| format!("could not create the import staging folder: {e}"))?;
        let extraction = match packs::extract_zip_to(&source, &staging, budget) {
            Ok(x) => x,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(e);
            }
        };
        let children: Vec<PathBuf> = std::fs::read_dir(&staging)
            .map(|r| r.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        let extracted = match children.as_slice() {
            [only] if only.is_dir() => only.clone(),
            _ => staging.clone(),
        };
        let name = safe_pack_name(&stem);
        let mut target = packs_dir.join(&name);
        let mut n = 2;
        while target.exists() && n < 10_000 {
            target = packs_dir.join(format!("{name} ({n})"));
            n += 1;
        }
        let moved = std::fs::rename(&extracted, &target);
        let _ = std::fs::remove_dir_all(&staging);
        moved.map_err(|e| {
            format!(
                "could not move the packed files into {}: {e}",
                target.display()
            )
        })?;
        (target, true, archive_bytes, Some(extraction))
    } else {
        (source, false, 0, None)
    };
    let format = packs::detect_format(&root, managed);
    let mut scan = packs::scan_pack(&root, format, managed)?;
    if scan.pack.samples.is_empty() && scan.pack.presets.is_empty() {
        if managed {
            let _ = std::fs::remove_dir_all(&root);
        }
        return Err("that pack contains no readable samples or presets".into());
    }
    if let Some(x) = extraction {
        scan.report.archive_bytes = archive_bytes;
        scan.report.extracted_bytes = x.extracted_bytes;
        scan.report.skipped_count += x.skipped_count;
        scan.report.skipped.extend(x.skipped);
    }
    Ok(packs::PackImport {
        pack: scan.pack,
        report: scan.report,
    })
}

fn safe_pack_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')') {
                c
            } else {
                ' '
            }
        })
        .collect();
    let joined = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed: String = joined.trim_matches(['.', ' ']).chars().take(64).collect();
    if trimmed.is_empty() {
        "Imported pack".into()
    } else {
        trimmed
    }
}
