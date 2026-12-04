//! Editing operations and undo, against the behaviour of `src/store.ts`.

use openbeats_app::history::History;
use openbeats_app::model::{Project, ProjectFile};
use std::time::{Duration, Instant};

fn demo() -> Project {
    ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project
}

#[test]
fn add_channel_creates_its_strip_and_selects_it() {
    let mut p = demo();
    let strips = p.strips.len();
    let id = p.add_channel("snare");
    let ch = p.channel(&id).unwrap().clone();
    assert_eq!(ch.name, "Snare");
    assert_eq!(ch.root, 38.0);
    assert_eq!(p.strips.len(), strips + 1);
    assert_eq!(p.strips.last().unwrap().id, ch.mixer);
    assert_eq!(p.selected_channel.as_deref(), Some(id.as_str()));
    p.remove_channel(&id);
    assert!(p.channel(&id).is_none());
    assert_eq!(p.strips.len(), strips);
}

#[test]
fn notes_add_move_resize_and_delete() {
    let mut p = demo();
    let ch = p.channels[0].id.clone();
    let before = p.notes(&ch).len();
    let id = p.add_note(&ch, 60.0, 3.0, 2.0, 0.7);
    p.move_note(&ch, &id, 5.0, 64.0);
    p.resize_note(&ch, &id, 0.0);
    let n = p.notes(&ch).iter().find(|n| n.id == id).unwrap();
    assert_eq!((n.start, n.pitch, n.len), (5.0, 64.0, 0.25));
    p.remove_note(&ch, &id);
    assert_eq!(p.notes(&ch).len(), before);
}

#[test]
fn patterns_and_clips() {
    let mut p = demo();
    let first = p.current_pattern.clone();
    let copy = p.duplicate_pattern(&first).unwrap();
    assert_eq!(p.current_pattern, copy);
    let a = p
        .pattern(&first)
        .unwrap()
        .notes
        .values()
        .flatten()
        .map(|n| n.id.clone())
        .collect::<Vec<_>>();
    assert!(p
        .pattern(&copy)
        .unwrap()
        .notes
        .values()
        .flatten()
        .all(|n| !a.contains(&n.id)));
    let clip = p.add_clip(&copy, p.tracks.len() + 1, 16.0, p.pattern_len(&copy));
    assert!(p.tracks.len() >= 2);
    p.move_clip(&clip, 8.0, 0);
    p.remove_pattern(&copy);
    assert!(p.clips.iter().all(|c| c.id != clip));
    assert_eq!(p.current_pattern, p.patterns[0].id);
}

#[test]
fn undo_redo_and_coalescing() {
    let mut h = History::default();
    let mut p = demo();
    let t0 = Instant::now();
    let original_bpm = p.bpm;
    assert!(h.push(&p, Some("bpm"), t0));
    p.bpm += 1.0;
    // A drag within 900 ms folds into the same step.
    assert!(!h.push(&p, Some("bpm"), t0 + Duration::from_millis(300)));
    p.bpm += 1.0;
    assert!(h.push(&p, Some("bpm"), t0 + Duration::from_secs(5)));
    p.bpm += 1.0;
    let back = h.undo(&p).unwrap();
    assert_eq!(back.bpm, original_bpm + 2.0);
    let back2 = h.undo(&back).unwrap();
    assert_eq!(back2.bpm, original_bpm);
    assert!(h.undo(&back2).is_none());
    let fwd = h.redo(&back2).unwrap();
    assert_eq!(fwd.bpm, original_bpm + 2.0);
    assert!(h.can_redo());
}

#[test]
fn mixer_strips_effects_routes_and_sends() {
    let mut p = openbeats_app::model::ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    let a = p.add_strip();
    let b = p.add_strip();
    assert!(p.set_route(a, b));
    // b → a would loop back through a → b.
    assert!(!p.set_route(b, a));
    assert!(!p.add_send(b, a));
    assert!(p.add_send(a, 0) || p.strips.iter().any(|s| s.id == a));
    let sends_before = p.strips.iter().find(|s| s.id == b).unwrap().sends.len();
    assert!(p.add_send(b, 0));
    assert!(!p.add_send(b, 0), "duplicate send");
    p.set_send(b, sends_before, 2.0);
    assert_eq!(
        p.strips.iter().find(|s| s.id == b).unwrap().sends[sends_before]["amount"],
        1.0
    );

    let fx = p.add_effect(a, "comp").unwrap();
    let comp = &p.strips.iter().find(|s| s.id == a).unwrap().effects[0];
    assert_eq!(comp.params["ratio"], 4.0);
    p.set_effect_param(a, &fx, "ratio", 99.0);
    assert_eq!(
        p.strips.iter().find(|s| s.id == a).unwrap().effects[0].params["ratio"],
        20.0
    );
    let fx2 = p.add_effect(a, "reverb").unwrap();
    p.move_effect(a, &fx2, -1);
    assert_eq!(
        p.strips.iter().find(|s| s.id == a).unwrap().effects[0].id,
        fx2
    );
    p.remove_effect(a, &fx);
    assert_eq!(
        p.strips.iter().find(|s| s.id == a).unwrap().effects.len(),
        1
    );
    assert!(p.add_effect(a, "nope").is_none());

    let ch = p.channels[0].id.clone();
    p.set_channel_strip(&ch, b);
    p.set_sidechain(a, Some(b), 0.5);
    p.remove_strip(b);
    assert_eq!(p.channels[0].mixer, 0);
    let sa = p.strips.iter().find(|s| s.id == a).unwrap();
    assert_eq!(sa.route, 0);
    assert!(sa.sidechain.is_none());
    // Every snapshot still loads in the engine.
    openbeats_app::playback::pattern_playback(&p, 0).unwrap();
}

#[test]
fn snapshots_and_diff() {
    use openbeats_app::snapshots::{diff, Snapshots, LIMIT};
    let before = openbeats_app::model::ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    let mut s = Snapshots::default();
    assert!(s.capture_if_due(&before, 1_000));
    assert!(!s.capture_if_due(&before, 5_000), "throttled for 20 s");
    assert!(s.capture_if_due(&before, 21_000));
    for i in 0..50 {
        s.capture(&before, "Manual", 30_000 + i);
    }
    assert_eq!(s.entries.len(), LIMIT);
    assert_eq!(s.entries[0].at, 30_049);

    let mut after = before.clone();
    assert!(diff(&before, &after).is_empty());
    after.bpm = 128.0;
    after.channels[0].gain = 0.5;
    let ch = after.channels[1].id.clone();
    after.remove_channel(&ch);
    after.add_strip();
    let found: Vec<&str> = diff(&before, &after).iter().map(|c| c.template).collect();
    assert!(found.contains(&"Tempo {from} → {to} BPM"), "{found:?}");
    assert!(found.contains(&"Channel {name}: level, pan or routing changed"));
    assert!(found.contains(&"Channel removed: {name}"));
    assert!(found.contains(&"Mixer strip added: {name}"));
    let tempo = diff(&before, &after)
        .into_iter()
        .find(|c| c.template.starts_with("Tempo"))
        .unwrap();
    assert_eq!(tempo.vars[1], ("to", "128".to_string()));
}

#[test]
fn markers_and_loop_ranges() {
    let mut p = demo();
    p.markers.clear();
    let a = p.add_marker(32.4);
    let b = p.add_marker(0.0);
    let list = p.marker_list();
    assert_eq!(
        list.iter().map(|m| m.start).collect::<Vec<_>>(),
        vec![0.0, 32.0]
    );
    assert_eq!(list[1].name, "Marker 1");
    p.rename_marker(&a, "  Chorus  ");
    p.move_marker(&b, 8.0);
    assert_eq!(p.neighbour_marker(8.0, 1).unwrap().name, "Chorus");
    assert_eq!(p.neighbour_marker(32.0, -1).unwrap().id, b);
    assert!(p.neighbour_marker(32.0, 1).is_none());
    assert!(p.loop_from_marker(&b));
    assert_eq!(
        (p.loop_start, p.loop_end, p.loop_enabled),
        (8.0, 32.0, true)
    );
    p.set_loop(10.0, 4.0);
    assert_eq!((p.loop_start, p.loop_end), (4.0, 10.0));
    p.set_loop(5.0, 5.0);
    assert_eq!(p.loop_end, 6.0);
    p.remove_marker(&a);
    assert_eq!(p.marker_list().len(), 1);
}

#[test]
fn split_and_paste_clips_like_the_web_app() {
    let mut p = demo();
    let c = p.clips[0].clone();
    assert!(!p.split_clip_at(&c.id, c.start));
    let n = p.clips.len();
    assert!(p.split_clip_at(&c.id, c.start + 3.4));
    assert_eq!(p.clips.len(), n + 1);
    let (l, r) = (
        p.clips.iter().find(|x| x.start == c.start).unwrap(),
        p.clips.iter().find(|x| x.start == c.start + 3.0).unwrap(),
    );
    assert_eq!((l.len, r.len), (3.0, c.len - 3.0));
    let id = p.paste_clip(&c, 40.6).unwrap();
    let pasted = p.clips.iter().find(|x| x.id == id).unwrap();
    assert_eq!(
        (pasted.start, pasted.pattern.as_str()),
        (41.0, c.pattern.as_str())
    );
}
