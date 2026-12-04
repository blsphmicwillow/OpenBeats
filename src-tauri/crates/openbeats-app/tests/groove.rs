use openbeats_app::groove::{apply, from_notes, from_onsets, presets};
use openbeats_app::model::{Note, Project, ProjectFile};
use std::collections::HashSet;

fn note(id: &str, start: f64, vel: f64) -> Note {
    Note {
        id: id.into(),
        pitch: 60.0,
        start,
        len: 1.0,
        vel,
        extra: Default::default(),
    }
}

#[test]
fn swing_preset_pushes_offbeats_and_keeps_downbeats() {
    let swing = &presets()[1];
    assert_eq!(swing.slots.len(), 16);
    let notes = vec![
        note("a", 0.0, 1.0),
        note("b", 1.0, 1.0),
        note("c", 2.0, 1.0),
    ];
    let ids: HashSet<String> = notes.iter().map(|n| n.id.clone()).collect();
    let out = apply(&notes, &ids, swing, 1.0);
    assert_eq!(out[0].start, 0.0);
    assert!((out[1].start - 1.28).abs() < 1e-9);
    assert!((out[1].vel - 0.8).abs() < 1e-9);
    assert!((out[2].vel - 0.92).abs() < 1e-9);
    let half = apply(&notes, &ids, swing, 0.5);
    assert!((half[1].start - 1.14).abs() < 1e-9);
}

#[test]
fn extracted_groove_reproduces_the_feel() {
    let played = vec![
        note("a", 16.0, 1.0),
        note("b", 17.2, 0.5),
        note("c", 18.0, 0.75),
        note("d", 19.1, 0.5),
    ];
    let refs: Vec<&Note> = played.iter().collect();
    let g = from_notes(&refs, "Groove 1").unwrap();
    assert_eq!(g.slots.len(), 16);
    assert!((g.slots[1].offset - 0.2).abs() < 1e-9);
    assert!((g.slots[3].offset - 0.1).abs() < 1e-9);
    assert_eq!(g.slots[5].offset, 0.0);
    assert!(g.slots[0].vel > g.slots[1].vel);
    let straight = vec![note("x", 1.0, 0.8)];
    let ids: HashSet<String> = ["x".to_string()].into();
    assert!((apply(&straight, &ids, &g, 1.0)[0].start - 1.2).abs() < 1e-9);
    assert!(from_notes(&refs[..1], "one").is_none());
}

#[test]
fn onsets_turn_into_steps_at_the_tempo() {
    // 120 bpm: a 16th is 0.125 s; the second hit lands 0.025 s late.
    let g = from_onsets(&[(0.0, 1.0), (0.15, 0.5), (0.25, 1.0)], 120.0, "clip").unwrap();
    assert!((g.slots[1].offset - 0.2).abs() < 1e-9);
}

#[test]
fn project_keeps_own_grooves_and_applies_to_the_pattern() {
    let mut p: Project = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    assert!(p.grooves().is_empty());
    let mut g = presets()[1].clone();
    g.id = "gr_1".into();
    p.save_groove(g.clone());
    p.save_groove(g.clone());
    assert_eq!(p.grooves().len(), 1);
    let before: usize = p
        .patterns
        .iter()
        .map(|x| x.notes.values().map(Vec::len).sum::<usize>())
        .sum();
    p.apply_groove_to_pattern(&g, 1.0);
    let after: usize = p
        .patterns
        .iter()
        .map(|x| x.notes.values().map(Vec::len).sum::<usize>())
        .sum();
    assert_eq!(before, after);
    p.remove_groove("gr_1");
    assert!(p.grooves().is_empty());
    assert!(!p.extra.contains_key("grooves"));
}
