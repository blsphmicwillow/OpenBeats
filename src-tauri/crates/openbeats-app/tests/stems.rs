use openbeats_app::clip_dsp::ClipAudio;
use openbeats_app::stems::{base_name, separate};

fn mix(sr: u32, frames: usize) -> ClipAudio {
    // A held 80 Hz bass, a centred 440 Hz tone and clicks every 0.25 s.
    let ch = |side: f32| -> Vec<f32> {
        (0..frames)
            .map(|n| {
                let t = n as f32 / sr as f32;
                let click = if n % (sr as usize / 4) < 8 { 0.6 } else { 0.0 };
                0.3 * (2.0 * std::f32::consts::PI * 80.0 * t).sin()
                    + 0.2 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()
                    + click * side
            })
            .collect()
    };
    ClipAudio {
        sample_rate: sr,
        channels: vec![ch(1.0), ch(0.5)],
    }
}

#[test]
fn stems_sum_back_to_the_source() {
    let a = mix(22_050, 22_050);
    let stems = separate(&a);
    for c in 0..2 {
        let worst = (0..a.channels[c].len())
            .map(|n| {
                let sum: f32 = stems.iter().map(|s| s.channels[c][n]).sum();
                (sum - a.channels[c][n]).abs()
            })
            .fold(0.0f32, f32::max);
        assert!(worst < 1e-3, "channel {c} off by {worst}");
    }
}

#[test]
fn bass_lands_in_the_bass_stem() {
    let a = mix(22_050, 22_050);
    let [drums, bass, _, _] = separate(&a);
    let energy = |x: &ClipAudio| x.channels[0].iter().map(|v| v * v).sum::<f32>();
    assert!(energy(&bass) > 0.3 * energy(&a));
    assert!(energy(&bass) > energy(&drums));
}

#[test]
fn base_name_drops_only_a_real_extension() {
    let clip = serde_json::json!({ "name": "x", "media_ref": { "name": "Loop 1.wav" } });
    assert_eq!(base_name(&clip), "Loop 1");
    let clip = serde_json::json!({ "name": "v1.final take", "media_ref": {} });
    assert_eq!(base_name(&clip), "v1.final take");
}

#[test]
fn apply_stems_replaces_the_clip_with_four_coloured_tracks() {
    use openbeats_app::media::Imported;
    use openbeats_app::model::ProjectFile;
    let mut p = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    p.audio_clips.push(serde_json::json!({
        "id": "ac_src", "name": "Loop", "track": 0, "start_tick": 480,
        "length_ticks": 1920, "gain": 0.8, "media_ref": { "name": "Loop.wav" }
    }));
    let tracks = p.tracks.len();
    let files: Vec<Imported> = ["drums", "bass", "vocals", "other"]
        .iter()
        .map(|s| Imported {
            media_ref: serde_json::json!({ "name": format!("Loop ({s}).wav") }),
            seconds: 1.0,
            name: format!("Loop ({s}).wav"),
        })
        .collect();
    assert!(p.apply_stems("ac_src", &files));
    assert!(p.audio_clips.iter().all(|c| c["id"] != "ac_src"));
    assert_eq!(p.tracks.len(), tracks + 4);
    assert_eq!(p.tracks[tracks].name, "Loop · drums");
    assert_eq!(p.tracks[tracks + 3].color, "#4ecdc4");
    let made: Vec<_> = p.audio_clips.iter().rev().take(4).collect();
    assert!(made
        .iter()
        .all(|c| c["start_tick"] == 480 && c["gain"] == 0.8));
    assert_eq!(made[0]["track"], tracks + 3);
    assert!(!p.apply_stems("missing", &files));
}
