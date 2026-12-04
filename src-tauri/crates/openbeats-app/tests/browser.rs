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
        // A minimal valid 16-bit mono WAV with four silent frames.
        let mut wav = b"RIFF".to_vec();
        wav.extend(44u32.to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(44_100u32.to_le_bytes());
        wav.extend(88_200u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(8u32.to_le_bytes());
        wav.extend([0u8; 8]);
        z.start_file("Drums Vol 1/kicks/kick.wav", opts).unwrap();
        z.write_all(&wav).unwrap();
        z.start_file("Drums Vol 1/readme.txt", opts).unwrap();
        z.write_all(b"hi").unwrap();
        z.finish().unwrap();
    }
    let packs = dir.join("packs");
    let imported = openbeats_app::browser::import_pack(&zip_path, &packs).unwrap();
    let root = std::path::PathBuf::from(&imported.pack.root);
    assert!(root.join("kicks/kick.wav").exists());
    assert_eq!(imported.report.samples, 1);
    assert!(imported.report.archive_bytes > 0);
    assert!(imported.pack.managed);
    // A second import of the same archive lands beside the first.
    let again = openbeats_app::browser::import_pack(&zip_path, &packs).unwrap();
    assert_ne!(again.pack.root, imported.pack.root);
    // Folders are scanned in place.
    let folder = openbeats_app::browser::import_pack(&root, &packs).unwrap();
    assert!(!folder.pack.managed);
    assert!(openbeats_app::browser::import_pack(&dir.join("missing"), &packs).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
