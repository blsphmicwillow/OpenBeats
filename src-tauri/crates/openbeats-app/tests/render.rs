use openbeats_app::model::ProjectFile;
use openbeats_app::render::{encode_for_path, peak, render, Range, SAMPLE_RATE, TAIL_SECONDS};
use std::path::Path;

#[test]
fn the_demo_pattern_renders_audio_of_the_right_length() {
    let project = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    let mut calls = 0;
    let pcm = render(&project, Range::Pattern, |_| {
        calls += 1;
        true
    })
    .unwrap();
    let steps = project.pattern_steps(&project.current_pattern) as f32;
    let seconds = steps / (project.bpm as f32 * 4.0 / 60.0) + TAIL_SECONDS;
    let frames = pcm.len() / 2;
    assert!((frames as f32 - seconds * SAMPLE_RATE as f32).abs() < 2.0);
    assert!(peak(&pcm) > 0.05, "peak {}", peak(&pcm));
    assert!(peak(&pcm) <= 1.0);
    assert!(calls >= 2);
    let wav = encode_for_path(&pcm, Path::new("x.wav")).unwrap();
    assert_eq!(&wav[0..4], b"RIFF");
    assert!(encode_for_path(&pcm, Path::new("x.ogg")).is_err());
}

#[test]
fn rendering_can_be_cancelled() {
    let project = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    assert!(render(&project, Range::Song, |p| p < 0.01).is_err());
}
