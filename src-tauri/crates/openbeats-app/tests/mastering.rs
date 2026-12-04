use openbeats_app::mastering::{lufs_of, master, profile};

fn tone(amp: f32) -> Vec<f32> {
    (0..96_000)
        .flat_map(|i| {
            let s = amp * (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin();
            [s, s]
        })
        .collect()
}

#[test]
fn none_leaves_the_mix_alone() {
    let mut a = tone(0.5);
    let b = a.clone();
    master(&mut a, 48_000.0, "none");
    assert_eq!(a, b);
}

#[test]
fn targets_stay_under_their_ceiling_and_move_toward_their_loudness() {
    for id in ["spotify", "club", "soundcloud", "youtube"] {
        let mut a = tone(0.05);
        let before = lufs_of(&a);
        master(&mut a, 48_000.0, id);
        let p = profile(id);
        let peak = a.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(
            peak <= 10f32.powf(p.ceiling / 20.0) + 1e-4,
            "{id} peak {peak}"
        );
        assert!(lufs_of(&a) > before, "{id} got quieter");
    }
}

#[test]
fn unknown_target_falls_back_to_none() {
    assert_eq!(profile("nope").id, "none");
}

#[test]
fn mastered_export_at_44k_writes_a_44k_wav_and_ogg() {
    use openbeats_app::model::ProjectFile;
    use openbeats_app::render::{render_at, write_encoded, Range};
    use openbeats_audio::ExportFormat;
    let project = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .expect("demo loads")
        .project;
    let mut pcm = render_at(&project, Range::Pattern, 44_100, |_| true).expect("renders");
    master(&mut pcm, 44_100.0, "club");
    let ceiling = 10f32.powf(profile("club").ceiling / 20.0);
    assert!(pcm.iter().all(|s| s.abs() <= ceiling + 1e-4));
    let dir = std::env::temp_dir().join(format!("ob-master-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("a.wav");
    write_encoded(&pcm, 44_100, ExportFormat::Wav24, 5, &wav).expect("wav");
    let bytes = std::fs::read(&wav).unwrap();
    assert_eq!(
        u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
        44_100
    );
    assert_eq!(u16::from_le_bytes(bytes[34..36].try_into().unwrap()), 24);
    // OGG needs ffmpeg; only check it where ffmpeg is installed.
    if std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok()
    {
        let ogg = dir.join("a.ogg");
        write_encoded(&pcm, 44_100, ExportFormat::Ogg, 5, &ogg).expect("ogg");
        assert_eq!(&std::fs::read(&ogg).unwrap()[..4], b"OggS");
    }
    std::fs::remove_dir_all(&dir).ok();
}
