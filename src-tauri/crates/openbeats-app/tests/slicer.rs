use openbeats_app::model::ProjectFile;
use openbeats_app::slicer::*;
use serde_json::json;

#[test]
fn finds_hits_and_slices_clips() {
    let sr = 44_100.0;
    // Four decaying clicks a quarter second apart, after a short silence.
    let mut s = vec![0f32; 44_100];
    for hit in 0..4 {
        let at = 4_410 + hit * 11_025;
        for i in 0..3_000 {
            s[at + i] = 0.8 * (-(i as f32) / 600.0).exp() * if i % 2 == 0 { 1.0 } else { -1.0 };
        }
    }
    let onsets = detect_transients(&s, sr, 0.5, 0.05);
    assert_eq!(onsets.len(), 4, "{onsets:?}");
    for (i, t) in onsets.iter().enumerate() {
        assert!((t - (0.1 + i as f64 * 0.25)).abs() < 0.01, "{t}");
    }
    assert!(detect_transients(&vec![0.0; 44_100], sr, 1.0, 0.05).is_empty());

    let clip = json!({"id": "a", "start_tick": 960, "length_ticks": 1920, "source_offset_ticks": 0,
        "fade_in": 100, "fade_out": 50});
    // 120 BPM: 1 s = 960 ticks.
    assert_eq!(
        transient_slice_ticks(&clip, &onsets, 120.0),
        vec![960.0 + 96.0, 960.0 + 336.0, 960.0 + 576.0, 960.0 + 816.0]
    );
    assert_eq!(grid_slice_ticks(&clip, 4.0), vec![1440.0, 1920.0, 2400.0]);
    let (l, r) = split(&clip, 1440.0).unwrap();
    assert_eq!(
        (
            l["length_ticks"].as_f64(),
            r["start_tick"].as_f64(),
            r["source_offset_ticks"].as_f64()
        ),
        (Some(480.0), Some(1440.0), Some(480.0))
    );
    assert_eq!(
        (
            l["fade_out"].as_f64(),
            r["fade_in"].as_f64(),
            r["fade_out"].as_f64()
        ),
        (Some(0.0), Some(0.0), Some(50.0))
    );
    assert!(split(&clip, 960.0).is_none());

    let mut p = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    p.audio_clips = vec![clip];
    let ids = p.slice_audio_clip("a", &[1500.0, 1450.0, 99_999.0], Some(4.0));
    assert_eq!(ids.len(), 3);
    let starts: Vec<f64> = p
        .audio_clips
        .iter()
        .map(|c| c["start_tick"].as_f64().unwrap())
        .collect();
    assert_eq!(starts, vec![960.0, 1440.0, 1440.0]);
    let total: f64 = p
        .audio_clips
        .iter()
        .map(|c| c["length_ticks"].as_f64().unwrap())
        .sum();
    assert_eq!(total, 1920.0);
}
