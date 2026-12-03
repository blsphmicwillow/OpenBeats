use openbeats_app::media;
use openbeats_app::model::ProjectFile;
use openbeats_app::playback::{song_playback, song_snapshot_json};
use openbeats_app::render::{encode_for_path, peak, render, Range, SAMPLE_RATE};
use std::path::Path;

const DEMO: &str = include_str!("fixtures/demo.obeats");

/// One test so the media folder override is set once for the process.
#[test]
fn imported_audio_plays_in_song_mode_and_renders() {
    let dir = std::env::temp_dir().join(format!("ob-media-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("OPENBEATS_MEDIA_DIR", dir.join("cache"));

    // One second of a 220 Hz stereo tone at half scale.
    let sr = SAMPLE_RATE as f32;
    let tone: Vec<f32> = (0..SAMPLE_RATE as usize)
        .flat_map(|i| {
            let v = 0.5 * (i as f32 * 220.0 * std::f32::consts::TAU / sr).sin();
            [v, v]
        })
        .collect();
    let wav = dir.join("tone.wav");
    std::fs::write(&wav, encode_for_path(&tone, Path::new("tone.wav")).unwrap()).unwrap();

    let imported = media::import(&wav).unwrap();
    assert!(
        (imported.seconds - 1.0).abs() < 0.01,
        "{}",
        imported.seconds
    );
    let hash = imported.media_ref["hash"].as_str().unwrap().to_string();
    assert_eq!(hash.len(), 64);
    assert!(media::path_for(&hash, "wav").unwrap().exists());
    // Importing the same bytes again reuses the cache entry.
    assert_eq!(
        media::import(&wav).unwrap().media_ref["hash"],
        imported.media_ref["hash"]
    );

    let mut project = ProjectFile::parse(DEMO).unwrap().project;
    project.clips.clear();
    let track = project.tracks.len();
    let id = project.add_audio_clip(&imported, track, 0.0);
    assert_eq!(project.tracks.len(), track + 1);
    // 1 s at the demo tempo, in ticks (480 per beat).
    let ticks = (project.bpm * 480.0 / 60.0).round();
    assert_eq!(project.audio_clips[0]["length_ticks"].as_f64(), Some(ticks));

    let snap = song_snapshot_json(&project, 0);
    assert_eq!(snap["audio_clips"][0]["id"], id.as_str());
    assert_eq!(snap["audio_clips"][0]["media_ext"], "wav");
    let playback = song_playback(&project, 0).unwrap();
    assert_eq!(playback.audio_clips[0].samples.len(), tone.len());

    let out = render(&project, Range::Song, |_| true).unwrap();
    assert!(peak(&out) > 0.05, "rendered audio clip is silent");

    // Muting the track silences it.
    project.tracks[track].mute = true;
    assert_eq!(
        song_snapshot_json(&project, 0)["audio_clips"][0]["muted"],
        true
    );

    project.move_audio_clip(&id, 1920.0, track + 2);
    assert_eq!(project.audio_clips[0]["start_tick"].as_f64(), Some(1920.0));
    assert_eq!(project.tracks.len(), track + 3);
    project.set_audio_clip(&id, "gain", 9.0.into());
    assert_eq!(project.audio_clips[0]["gain"].as_f64(), Some(4.0));
    project.remove_audio_clip(&id);
    assert!(project.audio_clips.is_empty());

    // Sample channels: the sample survives a save and reaches the engine.
    let ch = project.add_sample_channel(&imported);
    assert_eq!(project.channel(&ch).unwrap().name, "tone");
    let text = ProjectFile::new(project.clone()).to_text();
    let reloaded = ProjectFile::parse(&text).unwrap().project;
    let snap = openbeats_app::playback::pattern_playback(&reloaded, 0).unwrap();
    let pc = snap.channels.iter().find(|c| c.id == ch).unwrap();
    assert_eq!(pc.sample.as_ref().unwrap().frames(), SAMPLE_RATE as usize);
    assert_eq!(pc.preset, "sample");
    let solo = openbeats_app::playback::channel_playback(&reloaded, &ch).unwrap();
    assert!(solo.sample.is_some());
    let mut broken = reloaded.clone();
    broken
        .channels
        .iter_mut()
        .find(|c| c.id == ch)
        .unwrap()
        .extra
        .remove("sample");
    let snap = openbeats_app::playback::pattern_playback(&broken, 0).unwrap();
    assert_eq!(
        snap.channels.iter().find(|c| c.id == ch).unwrap().preset,
        "pluck"
    );

    assert!(media::extension("x.MP3", "").unwrap() == "mp3");
    assert!(media::extension("x", "audio/x-wav").unwrap() == "wav");
    assert!(media::extension("x.txt", "text/plain").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
