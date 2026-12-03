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

    // Reference track: measured, matched, and played alone.
    use openbeats_app::reference;
    let r = reference::load(&wav).unwrap();
    let lufs = r.lufs.unwrap();
    assert!((-9.0..-5.0).contains(&lufs), "{lufs}");
    assert!((reference::match_gain(Some(-10.0), Some(-16.0)) - 0.501).abs() < 0.01);
    assert_eq!(reference::match_gain(Some(-10.0), None), 1.0);
    assert!(
        (reference::match_gain(Some(0.0), Some(-60.0)) - 10f64.powf(-24.0 / 20.0)).abs() < 1e-9
    );
    assert_eq!(reference::gain_db(1.0), "0.0 dB");
    assert_eq!(reference::gain_db(2.0), "+6.0 dB");
    let ab = reference::playback(&reloaded, &r, 0.5, 0).unwrap();
    assert_eq!(ab.audio_clips.len(), 1);
    assert!(!ab.audio_clips[0].samples.is_empty());
    assert!((ab.audio_clips[0].gain - 0.5).abs() < 1e-6);
    assert!(ab.channels.iter().all(|c| c.mute && c.inserts.is_empty()));
    let mut with_audio = reloaded.clone();
    with_audio.add_audio_clip(&imported, 0, 0.0);
    assert!(
        reference::mix_lufs(&reloaded).unwrap().is_none(),
        "silent song"
    );
    let mix = reference::mix_lufs(&with_audio).unwrap();
    assert!(mix.is_some_and(|m| m.is_finite()));

    // A recorded take lands in the cache like an imported file.
    let take = media::import_take(&vec![0.25; 44_100], 44_100, 1, "Take 1").unwrap();
    assert!((take.seconds - 1.0).abs() < 0.01);
    assert_eq!(take.name, "Take 1.wav");
    assert!(media::import_take(&[], 44_100, 1, "x").is_err());

    // Freeze: render a strip, play its audio instead of its notes, thaw.
    use openbeats_app::freeze;
    let mut song = ProjectFile::parse(DEMO).unwrap().project;
    let ch = song.channels[0].clone();
    let strip = ch.mixer;
    assert_eq!(
        freeze::blocker(&song, 0),
        Some("The master strip cannot be frozen")
    );
    assert!(freeze::blocker(&song, strip).is_none());
    let rendered = freeze::render(&song, strip).unwrap();
    assert!(rendered.seconds > 1.0, "{}", rendered.seconds);
    let print = freeze::fingerprint(&song, strip);
    song.set_frozen(strip, &rendered, print.clone());
    assert_eq!(
        freeze::fingerprint(&song, strip),
        print,
        "freezing does not change the fingerprint"
    );
    let snap = song_playback(&song, 0).unwrap();
    assert_eq!(snap.frozen_strips.len(), 1);
    assert!(!snap.frozen_strips[0].samples.is_empty());
    let json = song_snapshot_json(&song, 0);
    let frozen_notes = json["patterns"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["notes"].as_array().unwrap().iter())
        .filter(|n| n["channel"] == ch.id.as_str())
        .count();
    assert_eq!(frozen_notes, 0);
    let clips = song.audio_clips.len();
    song.freeze_to_audio(strip).unwrap();
    assert!(song.frozen(strip).is_none());
    assert_eq!(song.audio_clips.len(), clips + 1);

    // Destructive processing writes a new file and retimes a stretch.
    use openbeats_app::clip_dsp::{render_process, ClipProcess};
    let mut p2 = with_audio.clone();
    let cid = p2.audio_clips[0]["id"].as_str().unwrap().to_string();
    let len = p2.audio_clips[0]["length_ticks"].as_f64().unwrap();
    let file = render_process(&p2, &cid, &ClipProcess::Stretch(2.0)).unwrap();
    assert_eq!(file.name, "tone (stretch ×2).wav");
    assert!((file.seconds - 2.0).abs() < 0.01, "{}", file.seconds);
    p2.apply_processed(&cid, &ClipProcess::Stretch(2.0), &file);
    assert_eq!(
        p2.audio_clips[0]["length_ticks"].as_f64(),
        Some((len * 2.0).round())
    );
    assert_eq!(
        p2.audio_clips[0]["media_ref"]["hash"],
        file.media_ref["hash"]
    );

    assert!(media::extension("x.MP3", "").unwrap() == "mp3");
    assert!(media::extension("x", "audio/x-wav").unwrap() == "wav");
    assert!(media::extension("x.txt", "text/plain").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
