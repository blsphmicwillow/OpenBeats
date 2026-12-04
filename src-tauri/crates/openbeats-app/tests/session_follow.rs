use openbeats_app::model::{Project, ProjectFile};
use openbeats_app::session::{
    capture_changes, capture_to_clips, close_capture, commit_capture, follow_target, grid,
    set_follow, set_slot, Follow, FollowKind, Live,
};

fn demo() -> Project {
    ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project
}

fn filled(p: &mut Project) -> Vec<String> {
    let ids: Vec<String> = p.patterns.iter().map(|x| x.id.clone()).collect();
    set_slot(p, 0, 0, Some(ids[0].clone()));
    set_slot(p, 0, 2, Some(ids[1 % ids.len()].clone()));
    set_slot(p, 0, 3, Some(ids[0].clone()));
    ids
}

#[test]
fn follow_targets_wrap_around_filled_slots() {
    let mut p = demo();
    filled(&mut p);
    let g = grid(&p);
    assert_eq!(follow_target(&g, 0, 0, FollowKind::Next, 0.0), Some(2));
    assert_eq!(follow_target(&g, 0, 3, FollowKind::Next, 0.0), Some(0));
    assert_eq!(follow_target(&g, 0, 0, FollowKind::Previous, 0.0), Some(3));
    assert_eq!(follow_target(&g, 0, 3, FollowKind::First, 0.0), Some(0));
    assert_eq!(follow_target(&g, 0, 2, FollowKind::Again, 0.0), Some(2));
    assert_eq!(follow_target(&g, 0, 2, FollowKind::Stop, 0.0), None);
    assert_eq!(follow_target(&g, 0, 0, FollowKind::Other, 0.99), Some(3));
    assert_eq!(follow_target(&g, 0, 0, FollowKind::Random, 0.5), Some(2));
    assert_eq!(follow_target(&g, 1, 0, FollowKind::Next, 0.0), None);
}

#[test]
fn follow_actions_survive_store_and_fire_on_time() {
    let mut p = demo();
    let ids = filled(&mut p);
    set_follow(
        &mut p,
        0,
        0,
        Some(Follow {
            action: FollowKind::Next,
            bars: 2,
        }),
    );
    let g = grid(&p);
    assert_eq!(
        g.follow[0][0],
        Some(Follow {
            action: FollowKind::Next,
            bars: 2
        })
    );
    // Storing again (as any slot edit does) keeps the follow action.
    set_slot(&mut p, 1, 1, Some(ids[0].clone()));
    assert!(grid(&p).follow[0][0].is_some());
    // Clearing the slot drops it.
    let mut q = p.clone();
    set_slot(&mut q, 0, 0, None);
    assert!(grid(&q).follow[0][0].is_none());

    let mut live = Live::default();
    live.queue_slot(0, &ids[0], Some(0));
    assert!(live.advance(0, 16));
    assert!(!live.follow(&g, 0, 31, || 0.0));
    assert!(live.follow(&g, 31, 40, || 0.0));
    let slot = live.active[0].clone().unwrap();
    assert_eq!((slot.start, slot.scene), (32, Some(2)));
    // A queued launch wins over the follow action.
    set_follow(
        &mut p,
        0,
        2,
        Some(Follow {
            action: FollowKind::Stop,
            bars: 1,
        }),
    );
    let g = grid(&p);
    live.queue_slot(0, &ids[0], Some(3));
    assert!(!live.follow(&g, 40, 64, || 0.0));
    live.queued[0] = None;
    assert!(live.follow(&g, 40, 64, || 0.0));
    assert!(live.active[0].is_none());
}

#[test]
fn capture_turns_launches_into_playlist_clips() {
    let mut p = demo();
    let ids = filled(&mut p);
    let empty = Live::default();
    let mut live = Live::default();
    live.queue_slot(0, &ids[0], Some(0));
    live.advance(20, 4);
    let mut spans = Vec::new();
    capture_changes(&mut spans, &empty, &live, 20);
    let before = live.clone();
    live.queue_slot(0, &ids[1 % ids.len()], Some(2));
    live.advance(36, 4);
    capture_changes(&mut spans, &before, &live, 36);
    assert_eq!(spans.len(), 2);
    let closed = close_capture(&spans, 52);
    let clips = capture_to_clips(&closed, 64, 16);
    assert_eq!(clips[0], (0, ids[0].clone(), 68, 16));
    assert_eq!(clips[1].2, 84);
    let n = p.clips.len();
    let (count, bar) = commit_capture(&mut p, &spans, 52).unwrap();
    assert_eq!(count, 2);
    assert_eq!(p.clips.len(), n + 2);
    assert!(bar >= 1);
}
