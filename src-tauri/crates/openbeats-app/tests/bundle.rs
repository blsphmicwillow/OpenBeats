use openbeats_app::{bundle, media, model::ProjectFile};
use serde_json::json;

/// One test: the media folder override is process-wide.
#[test]
fn bundle_round_trip_relink_and_missing_media() {
    let dir = std::env::temp_dir().join(format!("ob-bundle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("OPENBEATS_MEDIA_DIR", dir.join("cache"));

    let tone: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.05).sin() * 0.4).collect();
    let wav = openbeats_audio::export::wav_f32_bytes(&tone, 48_000, 1);
    let imported = media::import_bytes("hit.wav", wav.clone()).unwrap();
    let mut p = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    p.audio_clips.push(
        json!({"id": "ac1", "media_ref": imported.media_ref, "track": 0,
        "start_tick": 0, "length_ticks": 480, "name": "hit"}),
    );
    p.channels[0].extra.insert(
        "sample".into(),
        json!({"id": "smp1", "name": "Hit", "root": 60, "media_ref": imported.media_ref}),
    );
    assert!(bundle::missing_media(&p).is_empty());

    let built = bundle::build(&p).unwrap();
    assert_eq!((built.media, built.samples), (1, 1));
    assert!(built.missing.is_empty());
    assert!(bundle::is_zip(&built.zip));

    // Another computer: an empty cache.
    std::fs::remove_dir_all(dir.join("cache")).unwrap();
    assert_eq!(bundle::missing_media(&p).len(), 1);
    let (opened, collected) = bundle::open(&built.zip).unwrap();
    assert_eq!(collected, 2);
    assert!(bundle::missing_media(&opened).is_empty());
    assert!(media::sample_data(&opened.channels[0].extra["sample"]["media_ref"]).is_some());
    assert_eq!(opened.audio_clips.len(), p.audio_clips.len());

    // Relink: the cache is gone again and the file sits in a moved folder.
    std::fs::remove_dir_all(dir.join("cache")).unwrap();
    let moved = dir.join("moved");
    std::fs::create_dir_all(&moved).unwrap();
    std::fs::write(moved.join("HIT.WAV"), &wav).unwrap();
    let mut q = opened.clone();
    assert_eq!(
        bundle::relink(&mut q, &[moved.join("other.wav"), moved.join("HIT.WAV")]),
        1
    );
    assert!(bundle::missing_media(&q).is_empty());
    assert!(bundle::open(b"not a zip").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
