//! OpenBeats on GPUI.
//!
//! The model and the playback conversion live here without any UI
//! dependency, so they are tested on every platform. The window is in
//! `main.rs` behind the `ui` feature.

pub mod model;
pub mod playback;
