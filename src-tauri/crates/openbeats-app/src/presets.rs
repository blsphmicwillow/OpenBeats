//! Instrument presets, exported from `PRESETS` in `src/model/defaults.ts`
//! (kept equal by `src/lib/gpuiParity.test.ts`).

use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Clone, Debug, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub category: String,
    pub blurb: String,
    pub root: f64,
    pub tone: f64,
    pub decay: f64,
    pub attack: f64,
    pub release: f64,
    pub gain: f64,
}

pub fn all() -> &'static [Preset] {
    static PRESETS: OnceLock<Vec<Preset>> = OnceLock::new();
    PRESETS.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/presets.json")).expect("presets.json parses")
    })
}

/// The preset with this id, or the first one (as `presetDef` does).
pub fn find(id: &str) -> &'static Preset {
    all().iter().find(|p| p.id == id).unwrap_or(&all()[0])
}
