use openbeats_app::midi_capture::{capture_notes, Buffer, Event, Kind};
use openbeats_app::model::ProjectFile;

fn on(pitch: u8, time: f64, step: Option<f64>) -> Event {
    Event {
        kind: Kind::On { pitch, vel: 0.8 },
        time,
        step,
    }
}
fn off(pitch: u8, time: f64, step: Option<f64>) -> Event {
    Event {
        kind: Kind::Off { pitch },
        time,
        step,
    }
}

#[test]
fn phrase_starts_after_the_last_pause() {
    let mut b = Buffer::default();
    b.push(on(60, 0.0, None));
    b.push(off(60, 0.5, None));
    b.push(on(62, 10.0, None));
    b.push(off(62, 10.5, None));
    b.push(on(64, 11.0, None));
    assert_eq!(b.notes(), 3);
    let phrase = b.phrase(4.0);
    assert_eq!(phrase.len(), 3);
    assert_eq!(phrase[0], on(62, 10.0, None));
}

#[test]
fn stopped_phrase_starts_on_step_zero_and_grows_the_pattern() {
    // 120 bpm: a step is 0.125 s.
    let events = [
        on(60, 5.0, None),
        off(60, 5.25, None),
        on(64, 9.0, None),
        off(64, 9.125, None),
    ];
    let p = capture_notes(&events, 120.0, 9.5, 0.0);
    assert!(!p.rolling);
    assert_eq!(p.notes.len(), 2);
    assert_eq!((p.notes[0].start, p.notes[0].len), (0.0, 2.0));
    assert_eq!(p.notes[1].start, 32.0);
    let mut proj = ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    let ch = proj.channels[0].id.clone();
    let before = proj.notes(&ch).len();
    assert_eq!(proj.write_capture(&ch, &p), 2);
    assert_eq!(proj.notes(&ch).len(), before + 2);
    assert!(proj.pattern_steps(&proj.current_pattern) > 32);
}

#[test]
fn rolling_phrase_keeps_positions_and_closes_held_keys() {
    let events = [
        on(60, 1.0, Some(4.0)),
        off(60, 1.2, Some(6.0)),
        on(67, 1.4, Some(8.5)),
    ];
    let p = capture_notes(&events, 120.0, 2.0, 1.0);
    assert!(p.rolling);
    assert_eq!(p.notes[0].start, 4.0);
    assert_eq!(p.notes[1].pitch, 67);
    assert!(p.notes[1].len > 0.0);
}
