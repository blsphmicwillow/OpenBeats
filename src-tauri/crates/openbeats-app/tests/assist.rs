use openbeats_app::assist::*;

fn sine(hz: f64, secs: f64, amp: f64, rate: u32) -> Vec<f32> {
    (0..(secs * rate as f64) as usize)
        .map(|i| (amp * (2.0 * std::f64::consts::PI * hz * i as f64 / rate as f64).sin()) as f32)
        .collect()
}

fn stereo(mono: &[f32]) -> Vec<f32> {
    mono.iter().flat_map(|v| [*v, *v]).collect()
}

#[test]
fn clipping_master_is_flagged_and_eq_stays_in_range() {
    let hot: Vec<f32> = sine(80.0, 2.0, 1.6, 44_100)
        .into_iter()
        .map(|v| v.clamp(-1.0, 1.0))
        .collect();
    let r = analyze(&stereo(&hot), 44_100);
    assert!(r.has("clip"));
    assert!(r.peak_db > -0.2);
    assert!(r.eq.iter().all(|g| (-6.0..=6.0).contains(g)));
    assert!(r.suggestion.starts_with("I would apply") || r.suggestion.contains("balanced"));
}

#[test]
fn quiet_master_is_flagged() {
    let r = analyze(&stereo(&sine(440.0, 1.0, 0.02, 44_100)), 44_100);
    assert!(r.has("quiet"));
    assert!(!r.has("clip"));
}

#[test]
fn dark_a_minor_progression_matches_the_web() {
    let p = generate_progression(9, "minor", "dark", 0);
    assert_eq!(p.bpm, 140);
    assert_eq!(p.scale, "A minor");
    let names: Vec<_> = p.chords.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Am7", "Fmaj7", "Dm7", "Em7"]);
    assert_eq!(p.chords[1].start, 16.0);
    let notes = progression_notes(&p.chords);
    assert_eq!(notes.len(), 16);
    assert_eq!(notes[0], (9.0, 0.0, 15.0, 0.8));
    assert_eq!(bass_line(&p.chords)[0], (24.0, 0.0, 14.0, 0.85));
}

#[test]
fn hummed_notes_are_transcribed() {
    let rate = 44_100;
    let mut take = sine(220.0, 0.5, 0.3, rate);
    take.extend(sine(329.63, 0.5, 0.3, rate));
    let frames = track_pitch(&take, rate, 1);
    let notes = hum_to_notes(&frames, 120.0);
    let pitches: Vec<f64> = notes.iter().map(|n| n.0).collect();
    assert_eq!(pitches, [57.0, 64.0]);
    assert_eq!(note_label(57.0), "A3");
    assert!(notes[1].1 > notes[0].1);
}
