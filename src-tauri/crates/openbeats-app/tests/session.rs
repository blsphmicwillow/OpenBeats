use openbeats_app::model::ProjectFile;
use openbeats_app::session::*;

fn demo() -> openbeats_app::model::Project {
    ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project
}

#[test]
fn grid_defaults_and_slots_persist() {
    let mut p = demo();
    let g = grid(&p);
    assert_eq!(
        (g.scenes, g.quantize, g.slots.len()),
        (DEFAULT_SCENES, 16, p.tracks.len())
    );
    let pat = p.patterns[0].id.clone();
    set_slot(&mut p, 0, 6, Some(pat.clone()));
    let g = grid(&p);
    assert_eq!(g.scenes, 7);
    assert_eq!(g.slots[0][6].as_deref(), Some(pat.as_str()));
    set_quantize(&mut p, 4);
    set_quantize(&mut p, 5);
    assert_eq!(grid(&p).quantize, 4);
    add_scene(&mut p);
    assert_eq!(grid(&p).scenes, 8);
    // Survives a save and reload.
    let text = ProjectFile::new(p.clone()).to_text();
    assert_eq!(grid(&ProjectFile::parse(&text).unwrap().project), grid(&p));
}

#[test]
fn launches_land_on_quantize_boundaries() {
    let mut live = Live::default();
    live.queue_slot(1, "a", None);
    assert!(!live.advance(3, 4), "not on a boundary");
    assert!(live.advance(4, 4));
    assert_eq!(
        live.active[1],
        Some(Slot {
            pattern: "a".into(),
            start: 4,
            scene: None
        })
    );
    assert!(!live.has_queued());
    live.queue_stop_all();
    assert!(live.advance(16, 16));
    assert!(!live.is_playing());
}

#[test]
fn snapshot_repeats_each_slot_from_its_start() {
    let p = demo();
    let pat = p.patterns[0].clone();
    let plen = p.pattern_steps(&pat.id) as u64;
    let mut live = Live::default();
    live.queue_slot(0, &pat.id, None);
    live.advance(4, 4);
    let snap = snapshot_json(&p, &live, 37);
    let len = snap["steps"].as_u64().unwrap();
    assert_eq!(len % plen, 0);
    assert_eq!(snap["start_step"].as_u64().unwrap(), 37 % len);
    let per_loop: usize = pat
        .notes
        .iter()
        .filter(|(c, _)| p.channel_audible(c))
        .map(|(_, v)| v.len())
        .sum::<usize>()
        * (len / plen) as usize;
    assert_eq!(snap["notes"].as_array().unwrap().len(), per_loop);
    // A note on pattern step 0 now sounds on clock steps 4, 4 + plen, …
    let starts: Vec<f64> = snap["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["start"].as_f64().unwrap())
        .collect();
    if pat.notes.values().flatten().any(|n| n.start == 0.0) {
        assert!(starts.contains(&((4 % plen) as f64)));
    }
    playback(&p, &live, 37).unwrap();
}
