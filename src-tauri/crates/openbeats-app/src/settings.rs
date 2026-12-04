//! App preferences for the GPUI app, stored as JSON in the platform config
//! folder (`openbeats/gpui-settings.json`).

use crate::themes::{self, Palette};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    /// Most recently opened or saved projects, newest first.
    pub recent: Vec<PathBuf>,
    /// Sample library folders shown in the Browser.
    pub sample_folders: Vec<PathBuf>,
    /// A built-in theme id (themes.rs) or `custom` for `custom_theme`.
    pub theme: String,
    /// "My theme": the user's editable palette.
    pub custom_theme: Option<Palette>,
    /// How knobs follow a drag: `vertical` (up) or `both` (up or right).
    pub knob_mode: String,
    /// Minutes between autosaves of a saved project; 0 turns it off.
    pub autosave_minutes: u32,
    /// The guided tour was finished or skipped; it no longer starts itself.
    pub tutorial_done: bool,
    /// Output device id (`devices::device_id`); None is the system default.
    pub audio_output: Option<String>,
    /// Its friendly name, shown while the device is unplugged.
    pub audio_output_label: Option<String>,
    /// Input device id for monitoring and audio recording.
    pub audio_input: Option<String>,
    /// Rebuild the stream with the device's smallest buffer.
    pub low_latency: bool,
    /// Level of the cue bus on outputs 3/4.
    pub cue_gain: f32,
    /// Show host-qualified device ids instead of friendly names.
    pub audio_dev_mode: bool,
    /// Export mastering target (`settings.masterTarget`): none, spotify, club…
    pub master_target: String,
    /// Named workspace layouts (View ▸ Workspace layouts).
    pub layouts: Vec<crate::library::WorkspaceLayout>,
    /// Learn modules marked complete (`openbeats.learn.v1`).
    pub learn_done: Vec<String>,
    /// The release whose update strip was dismissed (`dismissedUpdate`).
    pub dismissed_update: Option<String>,
    /// The Linux PipeWire bridge warning was acknowledged.
    pub bridge_banner_dismissed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "en".into(),
            recent: Vec::new(),
            sample_folders: Vec::new(),
            theme: "charcoal".into(),
            custom_theme: None,
            knob_mode: "vertical".into(),
            autosave_minutes: 2,
            tutorial_done: false,
            audio_output: None,
            audio_output_label: None,
            audio_input: None,
            low_latency: false,
            cue_gain: 1.0,
            audio_dev_mode: false,
            master_target: "none".into(),
            layouts: Vec::new(),
            learn_done: Vec::new(),
            dismissed_update: None,
            bridge_banner_dismissed: false,
        }
    }
}

/// `$XDG_CONFIG_HOME` or `~/.config` on Linux, `~/Library/Application Support`
/// on macOS, `%APPDATA%` on Windows.
pub fn config_dir() -> Option<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|h| h.join(".config")))
    };
    base.map(|b| b.join("openbeats"))
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        config_dir().map(|d| d.join("gpui-settings.json"))
    }

    /// Reads the settings; anything missing or unreadable gives defaults.
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path().ok_or("no config folder")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    /// The palette the UI should use now.
    pub fn palette(&self) -> Palette {
        if self.theme == "custom" {
            if let Some(p) = self.custom_theme {
                return p;
            }
        }
        themes::find(&self.theme).map_or(Palette::CHARCOAL, |t| t.palette)
    }

    /// Puts `path` first in the recent list, keeping eight.
    pub fn remember(&mut self, path: PathBuf) {
        self.recent.retain(|p| p != &path);
        self.recent.insert(0, path);
        self.recent.truncate(8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_files_fill_in_defaults_and_recent_is_capped() {
        let s: Settings = serde_json::from_str(r#"{"language":"de"}"#).unwrap();
        assert_eq!(s.language, "de");
        assert!(s.recent.is_empty());
        let mut s = Settings::default();
        for i in 0..10 {
            s.remember(PathBuf::from(format!("{i}.obeats")));
        }
        s.remember(PathBuf::from("5.obeats"));
        assert_eq!(s.recent.len(), 8);
        assert_eq!(s.recent[0], PathBuf::from("5.obeats"));
    }
}
