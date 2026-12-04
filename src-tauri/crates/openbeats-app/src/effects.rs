//! Insert effect definitions (`EFFECT_DEFS` in `src/model/defaults.ts`,
//! exported to `assets/effects.json` by `src/lib/gpuiParity.test.ts`).

use crate::model::{uid, Effect};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Clone, Debug, Deserialize)]
pub struct ParamDef {
    pub key: String,
    pub label: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub def: f64,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub log: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EffectDef {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub category: String,
    pub blurb: String,
    pub params: Vec<ParamDef>,
}

pub fn all() -> &'static [EffectDef] {
    static DEFS: OnceLock<Vec<EffectDef>> = OnceLock::new();
    DEFS.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/effects.json")).expect("effects.json parses")
    })
}

pub fn find(kind: &str) -> Option<&'static EffectDef> {
    all().iter().find(|d| d.kind == kind)
}

/// `createEffect`: a new insert with every parameter at its default.
pub fn create(kind: &str) -> Option<Effect> {
    let def = find(kind)?;
    Some(Effect {
        id: uid("fx"),
        kind: kind.into(),
        bypass: false,
        params: def.params.iter().map(|p| (p.key.clone(), p.def)).collect(),
        extra: Default::default(),
    })
}

/// A parameter value as the mixer shows it.
pub fn format(p: &ParamDef, v: f64) -> String {
    let digits = if p.step >= 1.0 {
        0
    } else if p.step >= 0.1 {
        1
    } else {
        2
    };
    match &p.unit {
        Some(u) => format!("{v:.digits$} {u}"),
        None => format!("{v:.digits$}"),
    }
}
