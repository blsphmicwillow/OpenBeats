use openbeats_app::mixer_folders::{group, mixer_rows, MixerRow};
use openbeats_app::model::{Project, ProjectFile};

fn demo() -> Project {
    ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project
}

#[test]
fn folders_file_strips_and_draw_where_the_first_member_sits() {
    let mut p = demo();
    let ids: Vec<u32> = p.strips.iter().map(|s| s.id).filter(|i| *i != 0).collect();
    let (a, b) = (ids[1], ids[3]);
    let f = p.create_folder("Drums", "#ff6b6b", &[a, b, 0]);
    assert_eq!(p.folder_members(&f), vec![a, b]);
    assert_eq!(group(p.strips.iter().find(|s| s.id == 0).unwrap()), "");
    let rows = mixer_rows(&p);
    // One row per unfiled strip plus one folder row in place of both members.
    assert_eq!(rows.len(), p.strips.len() - 1);
    let at = rows
        .iter()
        .position(|r| matches!(r, MixerRow::Folder(..)))
        .unwrap();
    assert_eq!(rows[at - 1], MixerRow::Strip(ids[0]));
    // The project still round-trips through JSON with its folders.
    let json = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back.mixer_folders(), p.mixer_folders());
}

#[test]
fn folder_mute_solo_collapse_rename_and_delete() {
    let mut p = demo();
    let id = p.strips[1].id;
    let f = p.create_folder("Bus", "#4ecdc4", &[id]);
    p.set_folder_mute(&f, true);
    p.set_folder_solo(&f, true);
    let s = p.strips.iter().find(|s| s.id == id).unwrap();
    assert!(s.mute && s.solo);
    p.toggle_folder(&f);
    p.rename_folder(&f, "Keys");
    p.recolor_folder(&f, "#7bd88f");
    let got = p.folder(&f).unwrap();
    assert!(got.collapsed);
    assert_eq!((got.name.as_str(), got.color.as_str()), ("Keys", "#7bd88f"));
    p.move_strip_to_folder(id, "nope");
    assert_eq!(p.folder_members(&f), vec![id]);
    p.delete_folder(&f);
    assert!(p.mixer_folders().is_empty());
    assert!(p
        .folder_of(p.strips.iter().find(|s| s.id == id).unwrap())
        .is_none());
}

#[test]
fn empty_folders_are_listed_last() {
    let mut p = demo();
    p.create_folder("Empty", "#ffa31a", &[]);
    assert!(
        matches!(mixer_rows(&p).last(), Some(MixerRow::Folder(f, m)) if f.name == "Empty" && m.is_empty())
    );
}
