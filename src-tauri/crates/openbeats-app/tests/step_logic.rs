//! Reference values from the web `src/model/stepLogic.ts` (same inputs), so
//! chance rolls, ratchets and conditions agree with the React app exactly.

use openbeats_app::model::{Note, Pattern};
use openbeats_app::step_logic::{hash01, label, resolve_notes, unroll_loops};
use serde_json::json;

fn note(id: &str, start: f64, len: f64, extra: serde_json::Value) -> Note {
    let mut v = json!({"id": id, "pitch": 60, "start": start, "len": len, "vel": 0.8});
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    serde_json::from_value(v).unwrap()
}

fn notes() -> Vec<Note> {
    vec![
        note("n1", 0.0, 1.0, json!({"chance": 0.5})),
        note("n2", 4.0, 2.0, json!({"ratchet": 3})),
        note("n3", 8.0, 1.0, json!({"cond": {"n": 2, "of": 4}})),
    ]
}

#[test]
fn hash_matches_the_web_app() {
    assert_eq!(hash01("0||n1|0"), 0.9847636637277901);
    assert_eq!(hash01("7|cl_9|abc|3"), 0.25876837223768234);
}

#[test]
fn resolved_loops_match_the_web_app() {
    let expected = [
        "n1@0/1,n2~0@4/0.6666666666666666,n2~1@4.666666666666667/0.6666666666666666,n2~2@5.333333333333333/0.6666666666666666",
        "n1@0/1,n2~0@4/0.6666666666666666,n2~1@4.666666666666667/0.6666666666666666,n2~2@5.333333333333333/0.6666666666666666,n3@8/1",
        "n2~0@4/0.6666666666666666,n2~1@4.666666666666667/0.6666666666666666,n2~2@5.333333333333333/0.6666666666666666",
        "n2~0@4/0.6666666666666666,n2~1@4.666666666666667/0.6666666666666666,n2~2@5.333333333333333/0.6666666666666666",
        "n1@0/1,n2~0@4/0.6666666666666666,n2~1@4.666666666666667/0.6666666666666666,n2~2@5.333333333333333/0.6666666666666666",
        "n2~0@4/0.6666666666666666,n2~1@4.666666666666667/0.6666666666666666,n2~2@5.333333333333333/0.6666666666666666,n3@8/1",
        "n1@0/1,n2~0@4/0.6666666666666666,n2~1@4.666666666666667/0.6666666666666666,n2~2@5.333333333333333/0.6666666666666666",
        "n2~0@4/0.6666666666666666,n2~1@4.666666666666667/0.6666666666666666,n2~2@5.333333333333333/0.6666666666666666",
    ];
    let list = notes();
    for (i, want) in expected.iter().enumerate() {
        let got: Vec<String> = resolve_notes(&list, i as i64, 7.0, "k")
            .iter()
            .map(|n| format!("{}@{}/{}", n.id, n.start, n.len))
            .collect();
        assert_eq!(&got.join(","), want, "loop {i}");
    }
    let p: Pattern = serde_json::from_value(json!({"id": "p", "name": "", "color": "", "bars": 1,
        "notes": {"c": serde_json::to_value(&list).unwrap()}}))
    .unwrap();
    assert_eq!(unroll_loops(Some(&p)), 8);
    assert_eq!(label(&list[0]), "50%");
    assert_eq!(label(&list[1]), "×3");
    assert_eq!(label(&list[2]), "2:4");
}

#[test]
fn pattern_playback_unrolls_step_logic_loops() {
    let mut p = openbeats_app::model::ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    let cur = p.current_pattern.clone();
    let len = p.pattern_steps(&cur) as u64;
    let plain = openbeats_app::playback::pattern_snapshot_json(&p, 0);
    assert_eq!(plain["steps"].as_u64(), Some(len));
    // Every note becomes a 2:4 conditional triplet ratchet.
    let pat = p.patterns.iter_mut().find(|x| x.id == cur).unwrap();
    for n in pat.notes.values_mut().flatten() {
        n.extra.insert("cond".into(), json!({"n": 2, "of": 4}));
        n.extra.insert("ratchet".into(), json!(3));
    }
    let snap = openbeats_app::playback::pattern_snapshot_json(&p, 0);
    assert_eq!(snap["steps"].as_u64(), Some(len * 4));
    let notes = snap["notes"].as_array().unwrap();
    assert_eq!(notes.len(), plain["notes"].as_array().unwrap().len() * 3);
    // Only the second loop plays, and ratchets land between steps.
    assert!(notes.iter().all(|n| {
        let s = n["start"].as_f64().unwrap();
        s >= len as f64 && s < 2.0 * len as f64
    }));
    assert!(notes
        .iter()
        .any(|n| n["start"].as_f64().unwrap().fract() > 0.0));
    openbeats_app::playback::pattern_playback(&p, 0).unwrap();
}

#[test]
fn step_logic_edits_set_and_clear_fields() {
    use openbeats_app::step_logic::StepPatch;
    let mut p = openbeats_app::model::ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    let ch = p.channels[0].id.clone();
    let step = (0..16).find(|s| p.step_note(&ch, *s).is_some()).unwrap();
    p.set_step_logic(
        &ch,
        step,
        StepPatch {
            chance: Some(0.25),
            ratchet: Some(3),
            cond: Some(Some((1, 4))),
        },
    );
    assert_eq!(label(p.step_note(&ch, step).unwrap()), "25% ×3 1:4");
    p.set_step_logic(&ch, step, StepPatch::RESET);
    let n = p.step_note(&ch, step).unwrap();
    assert_eq!(label(n), "");
    assert!(n.extra.is_empty());
    p.reroll_chance(41);
    assert_eq!(openbeats_app::step_logic::seed(&p), 42.0);
}
