//! Crash-loop guard for automatic updates.
//!
//! Before an install the app records which build it is moving to. Each start
//! of that build counts as a failed start until the frontend reports it
//! healthy. Two failed starts in a row pause automatic installs, so a build
//! that cannot start is not re-applied forever and the user is told why.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Failed starts of a freshly installed build before auto-installs pause.
pub const FAILED_STARTS_TO_PAUSE: u32 = 2;

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub struct Health {
    /// Build being installed and not yet confirmed healthy.
    pub pending_to: Option<u64>,
    /// Build that installed it.
    pub from: Option<u64>,
    pub failed_starts: u32,
    pub paused: bool,
}

impl Health {
    pub fn record_install(&mut self, from: u64, to: u64) {
        self.pending_to = Some(to);
        self.from = Some(from);
        self.failed_starts = 0;
        // Installing a new build (e.g. a fix the user fetched by hand) ends a pause;
        // if it also fails to start twice, the guard pauses again.
        self.paused = false;
    }

    /// Called once per launch. A start of the pending build counts as failed
    /// until `mark_healthy`; a start of any other build means the install
    /// never happened, so the record is dropped.
    pub fn on_startup(&mut self, current: u64) {
        match self.pending_to {
            Some(pending) if pending == current => {
                self.failed_starts += 1;
                if self.failed_starts >= FAILED_STARTS_TO_PAUSE {
                    self.paused = true;
                }
            }
            Some(_) => {
                self.pending_to = None;
                self.from = None;
                self.failed_starts = 0;
            }
            None => {}
        }
    }

    pub fn mark_healthy(&mut self, current: u64) {
        if self.pending_to == Some(current) {
            self.pending_to = None;
            self.from = None;
            self.failed_starts = 0;
        }
    }

    /// The user chose to resume automatic installs.
    pub fn resume(&mut self) {
        *self = Health::default();
    }
}

/// Missing or unreadable state is treated as "nothing pending".
pub fn load(path: &Path) -> Health {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes atomically (temp file, then rename) so a crash mid-write cannot
/// leave a half-written file.
pub fn save(path: &Path, health: &Health) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(health)?)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_update_clears_pending() {
        let mut h = Health::default();
        h.record_install(56, 57);
        h.on_startup(57);
        h.mark_healthy(57);
        assert_eq!(h, Health::default());
    }

    #[test]
    fn two_failed_starts_pause() {
        let mut h = Health::default();
        h.record_install(56, 57);
        h.on_startup(57); // crashed before healthy
        h.on_startup(57); // crashed again
        assert!(h.paused);
        assert_eq!(h.failed_starts, FAILED_STARTS_TO_PAUSE);
    }

    #[test]
    fn one_failed_start_does_not_pause() {
        let mut h = Health::default();
        h.record_install(56, 57);
        h.on_startup(57);
        assert!(!h.paused);
        h.mark_healthy(57);
        assert!(!h.paused);
        assert_eq!(h.pending_to, None);
    }

    #[test]
    fn install_that_never_happened_is_forgotten() {
        let mut h = Health::default();
        h.record_install(56, 57);
        h.on_startup(56); // still the old build: the install did not run
        assert_eq!(h.pending_to, None);
        assert_eq!(h.failed_starts, 0);
        assert!(!h.paused);
    }

    #[test]
    fn resume_unpauses_and_clears() {
        let mut h = Health::default();
        h.record_install(56, 57);
        h.on_startup(57);
        h.on_startup(57);
        h.resume();
        assert_eq!(h, Health::default());
    }

    #[test]
    fn a_new_install_lifts_a_pause() {
        let mut h = Health::default();
        h.record_install(56, 57);
        h.on_startup(57);
        h.on_startup(57);
        assert!(h.paused);
        h.record_install(57, 58); // the user installed a fix by hand
        assert!(!h.paused);
        assert_eq!(h.pending_to, Some(58));
    }

    #[test]
    fn corrupt_file_loads_default_and_save_round_trips() {
        let dir = std::env::temp_dir().join(format!("openbeats-health-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("update-health.json");
        std::fs::write(&path, "{nope").unwrap();
        assert_eq!(load(&path), Health::default());
        let mut h = Health::default();
        h.record_install(1, 2);
        save(&path, &h).unwrap();
        assert_eq!(load(&path), h);
        std::fs::remove_dir_all(&dir).ok();
    }
}
