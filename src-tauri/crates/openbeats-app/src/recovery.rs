//! Crash recovery. While a project has unsaved changes a copy is written to a
//! hidden `.recovery` file every 30 seconds; it is removed once the work is
//! saved. The next launch offers to restore it. The location is the one the
//! Tauri build used, so its snapshots are offered too.

use std::io::Write;
use std::path::{Path, PathBuf};

pub fn default_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("OPENBEATS_RECOVERY_FILE") {
        return Some(PathBuf::from(p));
    }
    crate::media::app_data_dir().map(|d| d.join(".recovery").join("session.obeats"))
}

/// Writes through a temporary file and a rename, so a crash mid-write never
/// leaves half a project behind.
pub fn write(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    let mut file = std::fs::File::create(&temporary)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&temporary, path)
}

/// The snapshot, if one is there and parses as a project.
pub fn read(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    crate::model::ProjectFile::parse(&text).ok().map(|_| text)
}

pub fn clear(path: &Path) {
    let _ = std::fs::remove_file(path);
}
