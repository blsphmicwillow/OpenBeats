use openbeats_app::browser::{filter, scan};

#[test]
fn scans_audio_recursively_and_filters_by_words() {
    let root = std::env::temp_dir()
        .join(format!("ob-browser-{}", std::process::id()))
        .join("Lib");
    for (dir, file) in [
        ("Drums/Kicks", "Kick 01.WAV"),
        ("Drums", "snare.flac"),
        ("", "notes.txt"),
        (".hidden", "x.wav"),
        ("Bass", "sub.mp3"),
    ] {
        let d = root.join(dir);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(file), b"x").unwrap();
    }
    let all = scan(std::slice::from_ref(&root));
    let names: Vec<_> = all
        .iter()
        .map(|e| (e.folder.as_str(), e.name.as_str()))
        .collect();
    assert_eq!(
        names,
        vec![
            ("Lib/Bass", "sub.mp3"),
            ("Lib/Drums", "snare.flac"),
            ("Lib/Drums/Kicks", "Kick 01.WAV")
        ]
    );
    assert_eq!(filter(&all, "drums kick").len(), 1);
    assert_eq!(filter(&all, "DRUMS").len(), 2);
    assert_eq!(filter(&all, "").len(), 3);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn zip_packs_unpack_their_audio_only() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("ob-zip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let zip_path = dir.join("Drums Vol 1.zip");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        let opts: zip::write::SimpleFileOptions = Default::default();
        z.start_file("kicks/kick.wav", opts).unwrap();
        z.write_all(b"RIFF").unwrap();
        z.start_file("readme.txt", opts).unwrap();
        z.write_all(b"hi").unwrap();
        z.start_file("../evil.wav", opts).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
    }
    let root = openbeats_app::browser::extract_pack(&zip_path, &dir.join("packs")).unwrap();
    assert!(root.join("kicks/kick.wav").exists());
    assert!(!root.join("readme.txt").exists());
    assert!(!dir.join("packs/evil.wav").exists() && !dir.join("evil.wav").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
