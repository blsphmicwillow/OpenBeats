use openbeats_app::midi::*;

#[test]
fn parses_messages() {
    assert_eq!(
        parse(&[0x90, 60, 127]),
        Some(MidiEvent::On {
            pitch: 60,
            velocity: 1.0
        })
    );
    assert_eq!(parse(&[0x91, 60, 0]), Some(MidiEvent::Off { pitch: 60 }));
    assert_eq!(parse(&[0x80, 61, 40]), Some(MidiEvent::Off { pitch: 61 }));
    assert_eq!(
        parse(&[0xb0, 64, 100]),
        Some(MidiEvent::Sustain { down: true })
    );
    assert_eq!(
        parse(&[0xb3, 7, 127]),
        Some(MidiEvent::Cc {
            controller: 7,
            value: 1.0,
            channel: 3
        })
    );
    assert_eq!(parse(&[0xf8]), None);
    assert_eq!(parse(&[0xe0, 0, 64]), None);
}

#[test]
fn takes_snap_and_respect_the_pedal() {
    let mut t = Take::new(1.0);
    assert!(t.note_on(60, 0.5, 0.2).is_empty());
    let done = t.note_off(60, 1.6);
    assert_eq!(
        done,
        vec![RecordedNote {
            pitch: 60,
            start: 0.0,
            len: 1.0,
            vel: 0.5
        }]
    );

    t.sustain(true, 2.0);
    t.note_on(62, 0.8, 2.0);
    assert!(t.note_off(62, 2.5).is_empty(), "held by the pedal");
    let done = t.sustain(false, 4.1);
    assert_eq!(done[0].len, 2.0);

    let mut raw = Take::new(0.0);
    raw.note_on(64, 1.0, 1.25);
    // Re-striking a held key ends the first note.
    let ended = raw.note_on(64, 1.0, 2.0);
    assert_eq!(ended[0].len, 0.75);
    assert_eq!(raw.finish(3.0).len(), 1);
}

#[test]
fn takes_wrap_into_the_pattern() {
    let mut p = openbeats_app::model::ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    let ch = p.channels[0].id.clone();
    let len = p.pattern_steps(&p.current_pattern) as f64;
    let before = p.notes(&ch).len();
    p.write_take(
        &ch,
        &[RecordedNote {
            pitch: 72,
            start: len + 3.0,
            len: 0.5,
            vel: 0.7,
        }],
    );
    let n = p.notes(&ch).last().unwrap();
    assert_eq!((p.notes(&ch).len(), n.start, n.len), (before + 1, 3.0, 0.5));
}

#[test]
fn midi_learn_links_and_drives_knobs() {
    let mut p = openbeats_app::model::ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project;
    let ch = p.channels[0].id.clone();
    let pan = Target::Channel {
        id: ch.clone(),
        param: "pan",
    };
    learn(&mut p, 10, 0, &pan);
    assert_eq!(link_label(&p, &pan).as_deref(), Some("CC 10 · ch 1"));
    assert!(apply_cc(&mut p, 10, 0, 64.0 / 127.0));
    assert_eq!(p.channels[0].pan, 0.0, "centre detent");
    apply_cc(&mut p, 10, 0, 1.0);
    assert_eq!(p.channels[0].pan, 1.0);
    // The same CC learned onto another knob moves the link.
    let gain = Target::Strip {
        id: 0,
        param: "gain",
    };
    learn(&mut p, 10, 0, &gain);
    assert!(link_label(&p, &pan).is_none());
    apply_cc(&mut p, 10, 0, 0.5);
    assert_eq!(p.strips[0].gain, 0.65);
    assert!(!apply_cc(&mut p, 11, 0, 0.5));
    unlink(&mut p, &gain);
    assert!(link_label(&p, &gain).is_none());
}
