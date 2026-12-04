use openbeats_app::library::{self, WorkspaceLayout};
use openbeats_app::model::ProjectFile;

fn demo() -> openbeats_app::model::Project {
    ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ob-lib-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn blank_project_is_the_web_blank_song() {
    let p = library::blank_project();
    assert_eq!(p.name, "Untitled");
    assert_eq!(p.channels.len(), 5);
    assert_eq!(p.patterns.len(), 1);
    assert_eq!(p.tracks.len(), 4);
    assert!(p.clips.is_empty());
    assert_eq!(p.current_pattern, p.patterns[0].id);
}

#[test]
fn library_seeds_saves_replaces_and_protects_the_tutorial() {
    let dir = tmp("cycle");
    library::ensure(&dir, &demo()).unwrap();
    let list = library::list(&dir);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, library::TUTORIAL_ID);
    assert_eq!(list[0].name, "Tutorial");

    let id = library::save(&dir, &demo(), "Night drive").unwrap();
    assert_eq!(library::list(&dir).len(), 2);
    // Saving the same name again replaces the entry.
    let again = library::save(&dir, &library::blank_project(), "Night drive").unwrap();
    assert_eq!(id, again);
    assert_eq!(library::list(&dir).len(), 2);
    assert_eq!(library::load(&dir, &id).unwrap().channels.len(), 5);

    assert!(library::delete(&dir, library::TUTORIAL_ID).is_err());
    assert!(library::load(&dir, "../etc").is_err());
    library::delete(&dir, &id).unwrap();
    assert_eq!(library::list(&dir).len(), 1);
    // A second ensure does not re-seed or touch anything.
    library::ensure(&dir, &demo()).unwrap();
    assert_eq!(library::list(&dir).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn layouts_restore_collapsed_folders_and_replace_by_name() {
    let mut p = demo();
    let a = p.create_folder("Drums", "#ff6b6b", &[1, 2]);
    let b = p.create_folder("Synths", "#6aa8ff", &[3]);
    p.toggle_folder(&a);
    let layout = WorkspaceLayout::capture(" Mixing ", "mixer", false, true, &p);
    assert_eq!(layout.name, "Mixing");
    assert_eq!(layout.collapsed_groups, vec![a.clone()]);

    p.toggle_folder(&a);
    p.toggle_folder(&b);
    layout.restore_folders(&mut p);
    let state: Vec<bool> = p.mixer_folders().iter().map(|f| f.collapsed).collect();
    assert_eq!(state, vec![true, false]);

    let mut all = vec![layout.clone()];
    library::upsert_layout(
        &mut all,
        WorkspaceLayout::capture("Mixing", "playlist", true, false, &p),
    );
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].tab, "playlist");
}

#[test]
fn release_check_compares_versions_like_the_web() {
    use library::{compare_versions, newer_release};
    assert!(compare_versions("v1.2.0", "1.1.9") > 0);
    assert_eq!(compare_versions("1.1.1", "v1.1.1"), 0);
    assert!(compare_versions("1.1.1-beta", "1.1.2") < 0);
    let data = serde_json::json!({"tag_name": "v9.0.0", "html_url": "https://github.com/x/y/releases/tag/v9.0.0"});
    assert_eq!(
        newer_release("1.1.1", &data),
        Some((
            "9.0.0".into(),
            "https://github.com/x/y/releases/tag/v9.0.0".into()
        ))
    );
    assert_eq!(newer_release("9.0.0", &data), None);
    let odd = serde_json::json!({"tag_name": "2.0.0", "html_url": "javascript:alert(1)"});
    assert!(newer_release("1.0.0", &odd)
        .unwrap()
        .1
        .starts_with("https://github.com/"));
}

#[test]
fn a_too_short_suggestion_is_refused_before_anything_is_sent() {
    assert!(openbeats_app::library::send_suggestion("  ok ").is_err());
}
