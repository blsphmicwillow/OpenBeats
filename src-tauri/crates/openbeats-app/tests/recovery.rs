use openbeats_app::model::ProjectFile;
use openbeats_app::recovery::{clear, read, write};

#[test]
fn snapshot_round_trip_and_rejects_garbage() {
    let dir = std::env::temp_dir().join(format!("ob-recovery-{}", std::process::id()));
    let path = dir.join(".recovery").join("session.obeats");
    assert!(read(&path).is_none());
    let demo = include_str!("fixtures/demo.obeats");
    let text = ProjectFile::new(ProjectFile::parse(demo).unwrap().project).to_text();
    write(&path, &text).unwrap();
    assert_eq!(read(&path).as_deref(), Some(text.as_str()));
    assert!(!path.with_extension("tmp").exists());
    write(&path, "not a project").unwrap();
    assert!(read(&path).is_none());
    clear(&path);
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(dir);
}
