//! Parity with the TypeScript app. The fixtures come from `demoProject()` and
//! `buildPlaybackSnapshot(project, false, 0)`; regenerate them with
//! `npm run gpui:fixtures` when the web model changes.

use openbeats_app::model::{Project, ProjectFile};
use openbeats_app::playback::{
    pattern_playback, pattern_snapshot_json, song_playback, song_snapshot_json,
};
use serde_json::Value;

const DEMO: &str = include_str!("fixtures/demo.obeats");
const DEMO_PLAYBACK: &str = include_str!("fixtures/demo.playback.json");
const DEMO_SONG: &str = include_str!("fixtures/demo.song.playback.json");

/// JSON equality where 118 and 118.0 are the same number.
fn same(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() < 1e-9, "{path}: {x} != {y}");
        }
        (Value::Object(x), Value::Object(y)) => {
            let mut kx: Vec<_> = x.keys().collect();
            let mut ky: Vec<_> = y.keys().collect();
            kx.sort();
            ky.sort();
            assert_eq!(kx, ky, "{path}: keys differ");
            for k in x.keys() {
                same(&x[k], &y[k], &format!("{path}.{k}"));
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: lengths differ");
            for (i, (a, b)) in x.iter().zip(y).enumerate() {
                same(a, b, &format!("{path}[{i}]"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}

fn demo() -> Project {
    ProjectFile::parse(DEMO).unwrap().project
}

#[test]
fn opening_and_saving_keeps_every_field() {
    let original: Value = serde_json::from_str(DEMO).unwrap();
    let saved: Value = serde_json::from_str(&ProjectFile::parse(DEMO).unwrap().to_text()).unwrap();
    same(&saved, &original, "$");
}

#[test]
fn unknown_fields_survive_a_round_trip() {
    let mut v: Value = serde_json::from_str(DEMO).unwrap();
    v["project"]["futureThing"] = serde_json::json!({"a": 1});
    v["project"]["channels"][0]["sample"] =
        serde_json::json!({"id": "s", "name": "kick.wav", "root": 60});
    let back: Value =
        serde_json::from_str(&ProjectFile::parse(&v.to_string()).unwrap().to_text()).unwrap();
    same(&back, &v, "$");
}

#[test]
fn rejects_other_formats() {
    assert!(ProjectFile::parse(r#"{"format":"x","version":1,"project":{}}"#).is_err());
    assert!(ProjectFile::parse("not json").is_err());
}

#[test]
fn pattern_snapshot_matches_the_web_app() {
    let expected: Value = serde_json::from_str(DEMO_PLAYBACK).unwrap();
    same(&pattern_snapshot_json(&demo(), 0), &expected, "$");
    pattern_playback(&demo(), 0).expect("engine accepts the snapshot");
}

#[test]
fn toggling_a_step_adds_then_removes_a_root_note() {
    let mut p = demo();
    let ch = p.channels[0].id.clone();
    let free = (0..32).find(|s| !p.step_on(&ch, *s)).unwrap();
    p.toggle_step(&ch, free);
    assert!(p.step_on(&ch, free));
    let added = p.current_pattern().unwrap().notes[&ch]
        .iter()
        .find(|n| n.start == free as f64)
        .unwrap()
        .clone();
    assert_eq!(
        added.pitch,
        p.channels[0].root + p.channels[0].transpose.unwrap_or(0.0)
    );
    assert_eq!(added.vel, 0.85);
    p.toggle_step(&ch, free);
    assert!(!p.step_on(&ch, free));
}

#[test]
fn muted_and_unsoloed_channels_are_left_out() {
    let mut p = demo();
    let first = p.channels[0].id.clone();
    p.channels[0].mute = true;
    let snap = pattern_snapshot_json(&p, 0);
    assert!(snap["notes"]
        .as_array()
        .unwrap()
        .iter()
        .all(|n| n["channel"] != first.as_str()));
    p.channels[0].mute = false;
    p.channels[1].solo = true;
    let solo = p.channels[1].id.clone();
    let snap = pattern_snapshot_json(&p, 0);
    assert!(snap["notes"]
        .as_array()
        .unwrap()
        .iter()
        .all(|n| n["channel"] == solo.as_str()));
}

#[test]
fn song_snapshot_matches_the_web_app() {
    let expected: Value = serde_json::from_str(DEMO_SONG).unwrap();
    same(&song_snapshot_json(&demo(), 0), &expected, "$");
    song_playback(&demo(), 0).expect("engine accepts the song snapshot");
}
