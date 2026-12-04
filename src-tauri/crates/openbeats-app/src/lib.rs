//! Synthra on GPUI.
//!
//! The model and the playback conversion live here without any UI
//! dependency, so they are tested on every platform. The window is in
//! `main.rs` behind the `ui` feature.

pub mod analyzer;
pub mod assist;
pub mod automation;
pub mod browser;
pub mod bundle;
pub mod changelog;
pub mod clap;
pub mod clip_dsp;
pub mod edit;
pub mod effects;
pub mod exchange;
pub mod freeze;
pub mod groove;
pub mod history;
pub mod i18n;
pub mod library;
pub mod mastering;
pub mod media;
pub mod midi;
pub mod midi_capture;
pub mod mixer_folders;
pub mod model;
pub mod note_tools;
pub mod playback;
pub mod presets;
pub mod recovery;
pub mod reference;
pub mod render;
pub mod session;
pub mod settings;
pub mod slicer;
pub mod snapshots;
pub mod stems;
pub mod step_logic;
pub mod themes;
pub mod track_folders;
pub mod updater;
