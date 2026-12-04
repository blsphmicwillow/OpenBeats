use openbeats_app::model::{Project, ProjectFile};
use openbeats_app::track_folders::{
    folder_id, playlist_rows, row_layout, PlaylistRow, FOLDER_ROW_H,
};

fn demo() -> Project {
    ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project
}

fn names(p: &Project) -> Vec<String> {
    p.tracks.iter().map(|t| t.name.clone()).collect()
}

#[test]
fn moving_a_track_carries_its_clips_and_session_column() {
    let mut p = demo();
    assert!(p.tracks.len() >= 3);
    p.extra.insert(
        "session".into(),
        serde_json::json!({"scenes": 1, "slots": [["a"], ["b"], ["c"]], "quantize": 16,
                           "follow": [[null], [{"action": "next", "bars": 2}], [null]]}),
    );
    let on0: Vec<String> = p
        .clips
        .iter()
        .filter(|c| c.track == 0)
        .map(|c| c.id.clone())
        .collect();
    let first = p.tracks[0].id.clone();
    p.move_track(0, 2);
    assert_eq!(p.tracks[2].id, first);
    assert!(on0
        .iter()
        .all(|id| p.clips.iter().find(|c| &c.id == id).unwrap().track == 2));
    assert_eq!(p.extra["session"]["slots"][2][0], "a");
    assert_eq!(p.extra["session"]["follow"][0][0]["action"], "next");
}

#[test]
fn removing_a_track_drops_its_clips_and_shifts_the_rest() {
    let mut p = demo();
    let n = p.tracks.len();
    let on0 = p.clips.iter().filter(|c| c.track == 0).count();
    let on1 = p.clips.iter().filter(|c| c.track == 1).count();
    let clips = p.clips.len();
    p.remove_track_at(0);
    assert_eq!(p.tracks.len(), n - 1);
    assert_eq!(p.clips.len(), clips - on0);
    assert_eq!(p.clips.iter().filter(|c| c.track == 0).count(), on1);
    let mut one = demo();
    one.tracks.truncate(1);
    one.remove_track_at(0);
    assert_eq!(one.tracks.len(), 1);
}

#[test]
fn folders_keep_members_together_and_hide_them_when_collapsed() {
    let mut p = demo();
    let before = names(&p);
    let id = p.create_track_folder(&[0, 2], "Drums", "#ff6b6b").unwrap();
    // Track 2 moves up next to track 0.
    assert_eq!(names(&p)[1], before[2]);
    assert_eq!(p.track_folder_members(&id), vec![0, 1]);
    let rows = playlist_rows(&p);
    assert!(matches!(&rows[0], PlaylistRow::Folder { members, .. } if members == &vec![0, 1]));
    assert_eq!(rows.len(), p.tracks.len() + 1);
    p.update_track_folder(&id, |f| f.collapsed = true);
    assert_eq!(playlist_rows(&p).len(), p.tracks.len() - 1);
    let layout = row_layout(&p);
    assert_eq!(layout[0].2, FOLDER_ROW_H);
    assert_eq!(layout[1].1, FOLDER_ROW_H);
    p.set_track_folder_flags(&id, Some(true), None);
    assert_eq!(p.track_folder_state(&id), (true, false, 2));
    p.set_track_folder(0, "");
    p.set_track_folder(1, "");
    // An emptied folder is dropped.
    assert!(p.track_folders().is_empty());
    assert!(p.tracks.iter().all(|t| folder_id(t).is_empty()));
}

#[test]
fn ungroup_keeps_tracks_in_place() {
    let mut p = demo();
    let id = p.create_track_folder(&[1], "Keys", "#4ecdc4").unwrap();
    let order = names(&p);
    p.ungroup_track_folder(&id);
    assert_eq!(names(&p), order);
    assert!(p.track_folders().is_empty());
}
