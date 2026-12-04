use openbeats_app::exchange::*;
use openbeats_app::model::ProjectFile;

fn demo() -> openbeats_app::model::Project {
    ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .unwrap()
        .project
}

#[test]
fn midi_round_trip_keeps_notes_tempo_and_names() {
    let song = song_from_project(&demo());
    assert!(!song.tracks.is_empty());
    let bytes = write_midi(&song);
    assert_eq!(&bytes[..4], b"MThd");
    let back = parse_midi(&bytes).unwrap();
    assert_eq!(back.bpm, (song.bpm * 10.0).round() / 10.0);
    assert_eq!(back.tracks.len(), song.tracks.len());
    for (a, b) in song.tracks.iter().zip(&back.tracks) {
        assert_eq!(a.name, b.name);
        assert_eq!(a.notes.len(), b.notes.len(), "{}", a.name);
        let (x, y) = (&a.notes[0], &b.notes[0]);
        assert_eq!(x.pitch, y.pitch);
        assert!((x.start - y.start).abs() < 0.05);
    }
}

#[test]
fn midi_reader_handles_running_status_and_format_zero() {
    // Format 0, 480 PPQ, running status note-ons with velocity 0 as offs.
    let track: Vec<u8> = vec![
        0x00, 0xff, 0x51, 0x03, 0x07, 0xa1, 0x20, // 120 bpm
        0x00, 0x91, 60, 100, // ch 2 on
        0x00, 64, 90, // running status
        0x83, 0x60, 60, 0, // +480: off (vel 0)
        0x00, 64, 0, 0x00, 0xff, 0x2f, 0x00,
    ];
    let mut f = b"MThd".to_vec();
    f.extend([0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xe0]);
    f.extend(b"MTrk");
    f.extend((track.len() as u32).to_be_bytes());
    f.extend(&track);
    let song = parse_midi(&f).unwrap();
    assert_eq!(song.bpm, 120.0);
    assert_eq!(song.tracks.len(), 1);
    assert_eq!(song.tracks[0].name, "MIDI Channel 2");
    assert_eq!(song.tracks[0].notes.len(), 2);
    assert_eq!(song.tracks[0].notes[0].len, 4.0); // one beat = 4 steps
    assert!(parse_midi(b"RIFF....").is_err());
}

#[test]
fn rpp_round_trip_with_markers() {
    let mut p = demo();
    p.add_marker(32.0);
    let song = song_from_project(&p);
    let text = write_rpp(&song);
    assert!(text.starts_with("<REAPER_PROJECT"));
    let back = parse_rpp(&text).unwrap();
    assert_eq!(back.bpm, song.bpm.clamp(20.0, 300.0));
    assert_eq!(back.tracks.len(), song.tracks.len());
    assert_eq!(back.tracks[0].notes.len(), song.tracks[0].notes.len());
    assert_eq!(back.markers.len(), song.markers.len());
    assert!(back.markers.iter().any(|m| (m.start - 32.0).abs() < 1e-3));
}

#[test]
fn als_reads_midi_clips_from_gzipped_xml() {
    use std::io::Write;
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<Ableton MajorVersion="5">
  <LiveSet>
    <Tracks>
      <MidiTrack Id="1">
        <Name><EffectiveName Value="Keys &amp; Co" /><UserName Value="" /></Name>
        <MidiClip Id="0" Time="4">
          <Notes><KeyTracks>
            <KeyTrack Id="0">
              <Notes>
                <MidiNoteEvent Time="0" Duration="0.5" Velocity="100" />
                <MidiNoteEvent Time="1" Duration="1" Velocity="64" />
              </Notes>
              <MidiKey Value="60" />
            </KeyTrack>
          </KeyTracks></Notes>
        </MidiClip>
      </MidiTrack>
      <AudioTrack Id="2" />
    </Tracks>
    <MasterTrack><DeviceChain><Mixer><Tempo><Manual Value="128.04" /></Tempo></Mixer></DeviceChain></MasterTrack>
  </LiveSet>
</Ableton>"#;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(xml.as_bytes()).unwrap();
    let song = parse_als(&gz.finish().unwrap()).unwrap();
    assert_eq!(song.bpm, 128.0);
    assert_eq!(song.tracks[0].name, "Keys & Co");
    assert_eq!(song.tracks[0].notes.len(), 2);
    assert_eq!(song.tracks[0].notes[0].start, 16.0);
    assert_eq!(song.tracks[0].notes[1].len, 4.0);
    assert_eq!(song.warnings.len(), 1);
    assert!(parse_als(b"not gzip").is_err());
}

#[test]
fn imported_song_becomes_a_playable_project() {
    let song = parse_midi(&write_midi(&song_from_project(&demo()))).unwrap();
    let p = project_from_song(&song).unwrap();
    assert_eq!(p.channels.len(), song.tracks.len());
    assert_eq!(p.patterns.len(), p.channels.len());
    assert_eq!(p.clips.len(), p.channels.len());
    assert_eq!(p.strips.len(), p.channels.len() + 1);
    assert_eq!(p.channels[0].mixer, 1);
    let total: usize = p
        .patterns
        .iter()
        .map(|pt| pt.notes.values().map(Vec::len).sum::<usize>())
        .sum();
    let want: usize = song.tracks.iter().map(|t| t.notes.len()).sum();
    assert_eq!(total, want);
    assert!(project_from_song(&Song {
        tracks: vec![],
        ..song
    })
    .is_err());
}
