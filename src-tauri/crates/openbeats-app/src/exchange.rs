//! Song exchange with other DAWs (`src/lib/daw/*`): Standard MIDI Files,
//! REAPER projects (import and export) and Ableton Live Sets (import). Only
//! musical data travels: notes, tempo, track names, programs and markers.

use crate::edit::new_strip;
use crate::model::{uid, Note, Pattern, Project, Track};
use serde_json::Map;
use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq)]
pub struct ExNote {
    pub pitch: f64,
    /// Start and length in 16th-note steps from the start of the song.
    pub start: f64,
    pub len: f64,
    /// 0..1
    pub vel: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExTrack {
    pub name: String,
    /// General MIDI program, when known.
    pub program: Option<u8>,
    pub notes: Vec<ExNote>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExMarker {
    pub name: String,
    pub start: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub name: String,
    pub bpm: f64,
    pub tracks: Vec<ExTrack>,
    pub markers: Vec<ExMarker>,
    /// `midi`, `als` or `rpp`.
    pub source: &'static str,
    /// Human-readable warnings, e.g. skipped audio tracks.
    pub warnings: Vec<String>,
}

fn clamp(n: f64, lo: f64, hi: f64) -> f64 {
    n.max(lo).min(hi)
}

/// `DEFAULT_THEME.channelColors`.
const COLORS: [&str; 12] = [
    "#ff8a3d", "#ffc93c", "#6fd08c", "#4cc9f0", "#7b8cff", "#c77dff", "#ff6b9d", "#f4a261",
    "#8ecae6", "#a3b18a", "#e76f51", "#5eead4",
];

// ---- Project ↔ Song (`project.ts`) ----

fn preset_for(name: &str, program: Option<u8>) -> &'static str {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&["kick", "bassdrum", "bass drum", "808"]) {
        return "kick";
    }
    if has(&["snare", "rim"]) {
        return "snare";
    }
    if has(&["clap"]) {
        return "clap";
    }
    if has(&["openhat", "open hat"]) {
        return "openhat";
    }
    if has(&["hat", "cymbal"]) {
        return "hat";
    }
    if has(&["drum", "perc"]) {
        return "kick";
    }
    if has(&["sub"]) {
        return "sub";
    }
    if has(&["bass"]) {
        return "bass";
    }
    if has(&["chord", "stab"]) {
        return "chords";
    }
    if has(&["pad", "string", "atmos"]) {
        return "pad";
    }
    if has(&["pluck", "guitar", "harp"]) {
        return "pluck";
    }
    if has(&["lead", "synth", "saw"]) {
        return "lead";
    }
    if has(&["piano", "key", "organ", "rhodes", "electric"]) {
        return "keys";
    }
    match program {
        Some(0..=15) => "keys",
        Some(32..=39) => "bass",
        Some(80..=87) => "lead",
        Some(88..=95) => "pad",
        Some(104..=111) => "pluck",
        _ => "keys",
    }
}

fn gm_program_for(preset: &str) -> u8 {
    match preset {
        "bass" | "sub" | "acidwell" => 38,
        "lead" | "pluck" | "prism" | "sundial" | "vector9" | "dice" | "chatter" | "dustdevil" => 81,
        "pad" | "chords" => 89,
        "keys" | "cordwood" | "hammerfelt" => 4,
        _ => 0,
    }
}

/// Arrangement notes per channel; a channel with no clips falls back to the
/// current pattern so a sketch still exports.
pub fn song_from_project(p: &Project) -> Song {
    let current = p.pattern(&p.current_pattern);
    let tracks = p
        .channels
        .iter()
        .map(|ch| {
            let mut notes = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for clip in &p.clips {
                let Some(pattern) = p.pattern(&clip.pattern) else {
                    continue;
                };
                for n in pattern.notes.get(&ch.id).into_iter().flatten() {
                    if n.start >= clip.len {
                        continue;
                    }
                    let start = clip.start + n.start;
                    if !seen.insert(format!("{}:{}:{}", n.pitch, start, n.len)) {
                        continue;
                    }
                    notes.push(ExNote {
                        pitch: n.pitch,
                        start,
                        len: n.len.min(clip.len - n.start),
                        vel: n.vel,
                    });
                }
            }
            if notes.is_empty() {
                for n in current
                    .and_then(|c| c.notes.get(&ch.id))
                    .into_iter()
                    .flatten()
                {
                    notes.push(ExNote {
                        pitch: n.pitch,
                        start: n.start,
                        len: n.len,
                        vel: n.vel,
                    });
                }
            }
            notes.sort_by(|a, b| {
                a.start
                    .total_cmp(&b.start)
                    .then(a.pitch.total_cmp(&b.pitch))
            });
            ExTrack {
                name: ch.name.clone(),
                program: Some(gm_program_for(&ch.preset)),
                notes,
            }
        })
        .filter(|t| !t.notes.is_empty())
        .collect();
    Song {
        name: p.name.clone(),
        bpm: p.bpm,
        tracks,
        markers: p
            .marker_list()
            .into_iter()
            .map(|m| ExMarker {
                name: m.name,
                start: m.start,
            })
            .collect(),
        source: "midi",
        warnings: Vec::new(),
    }
}

fn truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// A fresh project from an imported song (`projectFromExchange`).
pub fn project_from_song(song: &Song) -> Result<Project, String> {
    let mut p = crate::library::blank_project();
    p.channels.clear();
    p.patterns.clear();
    p.tracks.clear();
    p.clips.clear();
    p.markers.clear();
    p.strips = vec![new_strip(0, "Master", COLORS[0])];
    let mut ends = Vec::new();
    for (index, track) in song
        .tracks
        .iter()
        .filter(|t| !t.notes.is_empty())
        .take(32)
        .enumerate()
    {
        let end = track
            .notes
            .iter()
            .map(|n| n.start + n.len)
            .fold(16.0, f64::max);
        let bars = (end / 16.0).ceil().clamp(1.0, 64.0) as u32;
        let id = p.add_channel(preset_for(&track.name, track.program));
        let color = COLORS[index % COLORS.len()];
        let mut name = truncate(&track.name, 48);
        if name.is_empty() {
            name = format!("Track {}", index + 1);
        }
        let mixer = (index + 1) as u32;
        if let Some(ch) = p.channel_mut(&id) {
            ch.name = name.clone();
            ch.color = color.into();
            ch.mixer = mixer;
        }
        if let Some(s) = p.strips.iter_mut().find(|s| s.id == mixer) {
            s.name = name.clone();
            s.color = color.into();
            s.route = 0;
        }
        let notes = track
            .notes
            .iter()
            .map(|n| Note {
                id: uid("n"),
                pitch: clamp(n.pitch.round(), 0.0, 127.0),
                start: n.start.max(0.0),
                len: n.len.max(0.0625),
                vel: clamp(n.vel, 0.05, 1.0),
                extra: Map::new(),
            })
            .collect();
        let pat_id = uid("pat");
        p.patterns.push(Pattern {
            id: pat_id.clone(),
            name: format!("{name} — imported"),
            color: color.into(),
            bars,
            notes: BTreeMap::from([(id, notes)]),
            extra: Map::new(),
        });
        p.tracks.push(Track {
            id: uid("tr"),
            name,
            color: color.into(),
            mute: false,
            solo: false,
            height: 92.0,
            extra: Map::new(),
        });
        p.clips.push(crate::model::Clip {
            id: uid("cl"),
            pattern: pat_id,
            track: index,
            start: 0.0,
            len: ((end / 16.0).ceil() * 16.0).max(16.0),
            gain: None,
            pan: None,
            pitch: None,
            stretch: None,
            fade_in: None,
            fade_out: None,
            extra: Map::new(),
        });
        ends.push(end);
    }
    if p.channels.is_empty() {
        return Err("The file did not contain any playable notes".into());
    }
    for m in &song.markers {
        let mut name = truncate(&m.name, 64);
        if name.is_empty() {
            name = "Marker".into();
        }
        p.markers.push(serde_json::json!({
            "id": uid("mk"),
            "name": name,
            "start": m.start.max(0.0),
        }));
    }
    let max_end = ends.iter().copied().fold(16.0, f64::max);
    p.name = truncate(&song.name, 80);
    if p.name.is_empty() {
        p.name = "Imported song".into();
    }
    p.bpm = clamp(song.bpm, 20.0, 300.0);
    p.current_pattern = p.patterns[0].id.clone();
    p.selected_channel = Some(p.channels[0].id.clone());
    p.selected_strip = 1;
    p.loop_enabled = true;
    p.loop_start = 0.0;
    p.loop_end = ((max_end / 16.0).ceil() * 16.0).max(64.0);
    Ok(p)
}

// ---- Standard MIDI Files (`midi.ts`) ----

const PPQ: f64 = 96.0;

fn varint(value: f64) -> Vec<u8> {
    let mut v = value.round().max(0.0) as u32;
    let mut out = vec![(v & 0x7f) as u8];
    v >>= 7;
    while v > 0 {
        out.insert(0, ((v & 0x7f) | 0x80) as u8);
        v >>= 7;
    }
    out
}

fn meta(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0xff, kind];
    out.extend(varint(payload.len() as f64));
    out.extend_from_slice(payload);
    out
}

fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend((data.len() as u32).to_be_bytes());
    out.extend_from_slice(data);
    out
}

/// (tick, order, bytes); note-offs (order 1) sort before note-ons.
fn encode_track(mut events: Vec<(i64, u8, Vec<u8>)>) -> Vec<u8> {
    events.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut out = Vec::new();
    let mut last = 0;
    for (tick, _, bytes) in events {
        out.extend(varint((tick - last).max(0) as f64));
        last = tick;
        out.extend(bytes);
    }
    out.extend(varint(0.0));
    out.extend(meta(0x2f, &[]));
    out
}

fn step_to_tick(step: f64) -> i64 {
    (step * PPQ / 4.0).round() as i64
}

pub fn write_midi(song: &Song) -> Vec<u8> {
    let tempo = (60_000_000.0 / clamp(song.bpm, 20.0, 300.0)).round() as u32;
    let tempo_track = encode_track(vec![
        (0, 0, meta(0x03, truncate(&song.name, 120).as_bytes())),
        (0, 0, meta(0x51, &tempo.to_be_bytes()[1..])),
        (0, 0, meta(0x58, &[4, 2, 24, 8])),
    ]);
    let mut tracks = vec![chunk(b"MTrk", &tempo_track)];
    for (index, track) in song.tracks.iter().enumerate() {
        if track.notes.is_empty() {
            continue;
        }
        let channel = (index % 16) as u8;
        let mut events = vec![(0, 2, meta(0x03, truncate(&track.name, 120).as_bytes()))];
        if let Some(program) = track.program {
            events.push((0, 2, vec![0xc0 | channel, program.min(127)]));
        }
        for n in &track.notes {
            let pitch = clamp(n.pitch.round(), 0.0, 127.0) as u8;
            let start = step_to_tick(n.start);
            let end = step_to_tick(n.start + n.len.max(1.0 / 16.0));
            let vel = clamp((n.vel * 127.0).round(), 1.0, 127.0) as u8;
            events.push((start, 3, vec![0x90 | channel, pitch, vel]));
            events.push((end, 1, vec![0x80 | channel, pitch, 0]));
        }
        tracks.push(chunk(b"MTrk", &encode_track(events)));
    }
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(1u16.to_be_bytes());
    out.extend((tracks.len() as u16).to_be_bytes());
    out.extend((PPQ as u16).to_be_bytes());
    for t in tracks {
        out.extend(t);
    }
    out
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn done(&self) -> bool {
        self.pos >= self.bytes.len()
    }
    fn u8(&mut self) -> u32 {
        let b = self.bytes.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        b as u32
    }
    fn u16(&mut self) -> u32 {
        (self.u8() << 8) | self.u8()
    }
    fn u32(&mut self) -> u32 {
        (self.u16() << 16) | self.u16()
    }
    fn varint(&mut self) -> u32 {
        let mut v = 0u32;
        for _ in 0..4 {
            let b = self.u8();
            v = (v << 7) | (b & 0x7f);
            if b & 0x80 == 0 {
                break;
            }
        }
        v
    }
    fn take(&mut self, n: usize) -> &[u8] {
        let start = self.pos.min(self.bytes.len());
        let end = (self.pos + n).min(self.bytes.len());
        self.pos += n;
        &self.bytes[start..end]
    }
}

#[derive(Clone, Copy)]
struct MidiEvent {
    tick: u32,
    channel: u8,
    pitch: u8,
    velocity: u8,
    on: bool,
}

/// Note events, track name and (for the tempo track) tempo in BPM.
fn parse_track(bytes: &[u8]) -> (String, Vec<MidiEvent>, Option<f64>) {
    let mut r = Reader { bytes, pos: 0 };
    let (mut tick, mut running, mut name, mut bpm) = (0u32, 0u32, String::new(), None);
    let mut events = Vec::new();
    while !r.done() {
        tick = tick.wrapping_add(r.varint());
        let mut status = r.u8();
        if status < 0x80 {
            if running == 0 {
                break;
            }
            status = running;
            r.pos -= 1;
        }
        if status == 0xff {
            let kind = r.u8();
            let len = r.varint() as usize;
            let payload = r.take(len);
            if kind == 0x03 {
                name = String::from_utf8_lossy(payload).trim().to_string();
            }
            if kind == 0x51 && payload.len() >= 3 {
                let micros =
                    ((payload[0] as u32) << 16) | ((payload[1] as u32) << 8) | payload[2] as u32;
                if micros > 0 {
                    bpm = Some(60_000_000.0 / micros as f64);
                }
            }
            if kind == 0x2f {
                break;
            }
            continue;
        }
        if status == 0xf0 || status == 0xf7 {
            let n = r.varint() as usize;
            r.take(n);
            continue;
        }
        if status >= 0xf0 {
            if status == 0xf2 {
                r.take(2);
            } else if status != 0xf6 {
                r.take(1);
            }
            continue;
        }
        running = status;
        let command = status & 0xf0;
        let channel = (status & 0x0f) as u8;
        let d1 = r.u8() as u8;
        let d2 = if command == 0xc0 || command == 0xd0 {
            0
        } else {
            r.u8() as u8
        };
        if command == 0x90 {
            events.push(MidiEvent {
                tick,
                channel,
                pitch: d1,
                velocity: d2,
                on: d2 > 0,
            });
        } else if command == 0x80 {
            events.push(MidiEvent {
                tick,
                channel,
                pitch: d1,
                velocity: 0,
                on: false,
            });
        }
    }
    (name, events, bpm)
}

fn notes_from_events(events: &[MidiEvent], ppq: f64) -> Vec<ExNote> {
    let mut open: HashMap<(u8, u8), VecDeque<(u32, u8)>> = HashMap::new();
    let mut order: Vec<(u8, u8)> = Vec::new();
    let mut notes = Vec::new();
    let mut max_tick = 0;
    let steps = |ticks: f64| ticks / ppq * 4.0;
    for e in events {
        max_tick = max_tick.max(e.tick);
        let key = (e.channel, e.pitch);
        if e.on {
            if !open.contains_key(&key) {
                order.push(key);
            }
            open.entry(key).or_default().push_back((e.tick, e.velocity));
        } else if let Some((start, vel)) = open.get_mut(&key).and_then(VecDeque::pop_front) {
            notes.push(ExNote {
                pitch: e.pitch as f64,
                start: steps(start as f64),
                len: steps((e.tick - start) as f64).max(1.0 / 16.0),
                vel: clamp(vel as f64 / 127.0, 0.05, 1.0),
            });
        }
    }
    // Notes never released end at the last event (pitch 0, as the web does).
    for key in order {
        for (start, vel) in open.remove(&key).unwrap_or_default() {
            notes.push(ExNote {
                pitch: 0.0,
                start: steps(start as f64),
                len: steps((max_tick - start) as f64).max(1.0 / 16.0),
                vel: clamp(vel as f64 / 127.0, 0.05, 1.0),
            });
        }
    }
    notes.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then(a.pitch.total_cmp(&b.pitch))
    });
    notes
}

pub fn parse_midi(bytes: &[u8]) -> Result<Song, String> {
    let mut r = Reader { bytes, pos: 0 };
    if r.take(4) != b"MThd" {
        return Err("Not a Standard MIDI File".into());
    }
    let header_len = r.u32() as usize;
    let format = r.u16();
    let track_count = r.u16();
    let division = r.u16();
    r.take(header_len.saturating_sub(6));
    if division & 0x8000 != 0 {
        return Err("SMPTE-timed MIDI files are not supported".into());
    }
    // The web reads ticks at its own 96 PPQ only when writing; reading uses
    // the file's division so foreign files keep their timing.
    let ppq = if division == 0 { PPQ } else { division as f64 };
    let mut bpm = 120.0;
    let mut parsed = Vec::new();
    let mut i = 0;
    while i < track_count && !r.done() {
        let id = r.take(4).to_vec();
        let len = r.u32() as usize;
        let start = r.pos.min(bytes.len());
        let end = (start + len).min(bytes.len());
        r.pos = start + len;
        i += 1;
        if id != b"MTrk" {
            continue;
        }
        let (name, events, tempo) = parse_track(&bytes[start..end]);
        if i == 1 {
            if let Some(t) = tempo {
                bpm = t;
            }
        }
        parsed.push((name, events));
    }
    let mut tracks = Vec::new();
    if format == 0 {
        let mut by_channel: BTreeMap<u8, Vec<MidiEvent>> = BTreeMap::new();
        for (_, events) in &parsed {
            for e in events {
                by_channel.entry(e.channel).or_default().push(*e);
            }
        }
        for (channel, events) in by_channel {
            let notes = notes_from_events(&events, ppq);
            if !notes.is_empty() {
                tracks.push(ExTrack {
                    name: format!("MIDI Channel {}", channel + 1),
                    program: None,
                    notes,
                });
            }
        }
    } else {
        for (index, (name, events)) in parsed.iter().enumerate() {
            let notes = notes_from_events(events, ppq);
            if !notes.is_empty() {
                let name = if name.is_empty() {
                    format!("Track {}", index + 1)
                } else {
                    name.clone()
                };
                tracks.push(ExTrack {
                    name,
                    program: None,
                    notes,
                });
            }
        }
    }
    if tracks.is_empty() {
        return Err("This MIDI file contains no notes".into());
    }
    Ok(Song {
        name: "Imported MIDI".into(),
        bpm: clamp((bpm * 10.0).round() / 10.0, 20.0, 300.0),
        tracks,
        markers: Vec::new(),
        source: "midi",
        warnings: Vec::new(),
    })
}

// ---- REAPER (`rpp.ts`) ----

const RPP_PPQ: f64 = 960.0;

fn seconds_per_step(bpm: f64) -> f64 {
    60.0 / clamp(bpm, 20.0, 300.0) / 4.0
}

pub fn write_rpp(song: &Song) -> String {
    let bpm = clamp(song.bpm, 20.0, 300.0);
    let sps = seconds_per_step(bpm);
    let mut lines = vec![
        "<REAPER_PROJECT 0.1 \"7.0\" 0".to_string(),
        format!("  TEMPO {bpm} 4 4"),
        "  MASTER_FX 1".into(),
    ];
    for (i, m) in song.markers.iter().enumerate() {
        let name = truncate(&m.name.replace('"', "'"), 64);
        lines.push(format!(
            "  MARKER {} {:.6} \"{name}\" 0 0 1 B",
            i + 1,
            m.start.max(0.0) * sps
        ));
    }
    for track in &song.tracks {
        if track.notes.is_empty() {
            continue;
        }
        let end_step = track
            .notes
            .iter()
            .map(|n| n.start + n.len)
            .fold(f64::MIN, f64::max);
        let length = (end_step * sps).max(1.0);
        lines.extend([
            "  <TRACK".to_string(),
            format!("    NAME \"{}\"", track.name.replace('"', "'")),
            "    <ITEM".into(),
            "      POSITION 0".into(),
            format!("      LENGTH {length:.6}"),
            "      <SOURCE MIDI".into(),
            "        HASDATA 1 960 QN".into(),
        ]);
        let mut events = Vec::new();
        for n in &track.notes {
            let pitch = clamp(n.pitch.round(), 0.0, 127.0) as u8;
            let start = (n.start * (RPP_PPQ / 4.0)).round() as i64;
            let end = ((n.start + n.len.max(1.0 / 16.0)) * (RPP_PPQ / 4.0)).round() as i64;
            let vel = clamp((n.vel * 127.0).round(), 1.0, 127.0) as u8;
            events.push((start, 2, format!("90 {pitch:02X} {vel:02X}")));
            events.push((end, 1, format!("80 {pitch:02X} 00")));
        }
        events.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut last = 0;
        for (tick, _, line) in events {
            lines.push(format!("        E {} {line}", tick - last));
            last = tick;
        }
        lines.extend(["      >".to_string(), "    >".into(), "  >".into()]);
    }
    lines.push(">".into());
    lines.join("\n") + "\n"
}

pub fn parse_rpp(text: &str) -> Result<Song, String> {
    let bpm = text
        .lines()
        .find(|l| {
            l.trim_start().to_uppercase().starts_with("TEMPO ")
                || l.trim_start().to_uppercase().starts_with("TEMPO\t")
        })
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| *v != 0.0)
        .unwrap_or(120.0);
    let bpm = clamp(bpm, 20.0, 300.0);
    let sps = seconds_per_step(bpm);
    let q = RPP_PPQ / 4.0;
    let mut tracks = Vec::new();
    let mut markers = Vec::new();
    let (mut depth, mut track_depth, mut item_depth, mut source_depth) =
        (0i32, -1i32, -1i32, -1i32);
    let mut name = String::new();
    let mut position = 0.0;
    let mut open: Vec<(u8, VecDeque<(f64, f64)>)> = Vec::new();
    let mut closed: Vec<ExNote> = Vec::new();
    let mut ticks = 0.0;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('<') {
            depth += 1;
            let tag = rest.split_whitespace().next().unwrap_or("").to_uppercase();
            if tag == "TRACK" {
                track_depth = depth;
                name.clear();
            } else if tag == "ITEM" && track_depth >= 0 {
                item_depth = depth;
                position = 0.0;
            } else if tag == "SOURCE" && item_depth >= 0 {
                source_depth = depth;
                ticks = 0.0;
                open.clear();
                closed.clear();
            }
            continue;
        }
        if line == ">" {
            if item_depth == depth && item_depth >= 0 {
                let mut notes = std::mem::take(&mut closed);
                for (pitch, queue) in open.drain(..) {
                    for (tick, vel) in queue {
                        notes.push(ExNote {
                            pitch: pitch as f64,
                            start: tick / q,
                            len: ((ticks - tick) / q).max(1.0 / 16.0),
                            vel: clamp(vel / 127.0, 0.05, 1.0),
                        });
                    }
                }
                if position > 0.0 {
                    for n in &mut notes {
                        n.start += position / sps;
                    }
                }
                if !notes.is_empty() {
                    let n = if name.is_empty() {
                        format!("Track {}", tracks.len() + 1)
                    } else {
                        name.clone()
                    };
                    tracks.push(ExTrack {
                        name: n,
                        program: None,
                        notes,
                    });
                }
                item_depth = -1;
            }
            if track_depth == depth && track_depth >= 0 {
                track_depth = -1;
            }
            depth -= 1;
            continue;
        }
        let upper = line.to_uppercase();
        if depth == 1 && upper.starts_with("MARKER ") {
            // MARKER <n> <seconds> "<name>"
            let mut parts = line.splitn(4, char::is_whitespace).skip(2);
            let secs = parts.next().and_then(|s| s.parse::<f64>().ok());
            let quoted = parts
                .next()
                .and_then(|rest| rest.trim_start().strip_prefix('"'))
                .and_then(|rest| rest.split_once('"'))
                .map(|(n, _)| n);
            if let (Some(secs), Some(n)) = (secs, quoted) {
                let mut n = truncate(n, 64);
                if n.is_empty() {
                    n = format!("Marker {}", markers.len() + 1);
                }
                markers.push(ExMarker {
                    name: n,
                    start: (secs / sps).max(0.0),
                });
            }
        }
        if track_depth == depth && upper.starts_with("NAME ") {
            let v = line[5..].trim();
            let v = v.strip_prefix('"').unwrap_or(v);
            name = v.strip_suffix('"').unwrap_or(v).to_string();
        }
        if item_depth == depth && upper.starts_with("POSITION ") {
            position = line
                .split_whitespace()
                .nth(1)
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0);
        }
        if source_depth == depth && upper.starts_with("E ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            ticks += parts
                .get(1)
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let hex = |i: usize| {
                parts
                    .get(i)
                    .and_then(|v| u8::from_str_radix(v, 16).ok())
                    .unwrap_or(0)
            };
            let (status, d1, d2) = (hex(2), hex(3), hex(4));
            let command = status & 0xf0;
            let slot = match open.iter().position(|(p, _)| *p == d1) {
                Some(i) => i,
                None => {
                    open.push((d1, VecDeque::new()));
                    open.len() - 1
                }
            };
            if command == 0x90 && d2 > 0 {
                open[slot].1.push_back((ticks, d2 as f64));
            } else if command == 0x80 || command == 0x90 {
                if let Some((start, vel)) = open[slot].1.pop_front() {
                    closed.push(ExNote {
                        pitch: d1 as f64,
                        start: start / q,
                        len: ((ticks - start) / q).max(1.0 / 16.0),
                        vel: clamp(vel / 127.0, 0.05, 1.0),
                    });
                }
            }
        }
    }
    if tracks.is_empty() {
        return Err("No MIDI items were found in this REAPER project".into());
    }
    Ok(Song {
        name: "Imported REAPER project".into(),
        bpm,
        tracks,
        markers,
        source: "rpp",
        warnings: Vec::new(),
    })
}

// ---- Ableton Live Set (`als.ts`) ----

/// A minimal XML element tree: enough for Live Sets (no DTDs or entities
/// beyond the five predefined ones).
#[derive(Debug, Default)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<El>,
}

impl El {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
    /// `attrNumber`: the attribute, else `Value`, as a finite number.
    fn num(&self, name: &str) -> Option<f64> {
        let raw = self.attr(name).or_else(|| self.attr("Value"))?;
        raw.parse::<f64>().ok().filter(|v| v.is_finite())
    }
    /// Descendants in document order.
    fn descendants<'a>(&'a self, out: &mut Vec<&'a El>) {
        for c in &self.children {
            out.push(c);
            c.descendants(out);
        }
    }
    fn all(&self, name: &str) -> Vec<&El> {
        let mut out = Vec::new();
        self.descendants(&mut out);
        out.retain(|e| e.name == name);
        out
    }
    /// `querySelector` for a chain of descendant names.
    fn find(&self, path: &[&str]) -> Option<&El> {
        let (first, rest) = path.split_first()?;
        let mut out = Vec::new();
        self.descendants(&mut out);
        out.into_iter().filter(|e| e.name == *first).find_map(|e| {
            if rest.is_empty() {
                Some(e)
            } else {
                e.find(rest)
            }
        })
    }
    fn child(&self, name: &str) -> Option<&El> {
        self.children.iter().find(|c| c.name == name)
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn parse_xml(text: &str) -> Result<El, String> {
    let bad = || "The Ableton XML inside this file could not be parsed".to_string();
    let mut stack: Vec<El> = vec![El::default()];
    let mut rest = text;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt..];
        if rest.starts_with("<?") {
            rest = &rest[rest.find("?>").ok_or_else(bad)? + 2..];
            continue;
        }
        if rest.starts_with("<!--") {
            rest = &rest[rest.find("-->").ok_or_else(bad)? + 3..];
            continue;
        }
        if rest.starts_with("<!") {
            rest = &rest[rest.find('>').ok_or_else(bad)? + 1..];
            continue;
        }
        // Find the tag's end outside quoted attribute values.
        let mut end = None;
        let mut quote = None;
        for (i, c) in rest.char_indices().skip(1) {
            match (quote, c) {
                (None, '"' | '\'') => quote = Some(c),
                (Some(q), c) if c == q => quote = None,
                (None, '>') => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let end = end.ok_or_else(bad)?;
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            let done = stack.pop().ok_or_else(bad)?;
            if done.name != name.trim() || stack.is_empty() {
                return Err(bad());
            }
            stack.last_mut().ok_or_else(bad)?.children.push(done);
            continue;
        }
        let self_closing = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let name_end = tag.find(char::is_whitespace).unwrap_or(tag.len());
        let mut el = El {
            name: tag[..name_end].to_string(),
            ..Default::default()
        };
        let mut a = &tag[name_end..];
        while let Some(eq) = a.find('=') {
            let key = a[..eq].trim().to_string();
            let after = a[eq + 1..].trim_start();
            let q = after.chars().next().ok_or_else(bad)?;
            if q != '"' && q != '\'' {
                return Err(bad());
            }
            let close = after[1..].find(q).ok_or_else(bad)? + 1;
            el.attrs.push((key, unescape(&after[1..close])));
            a = &after[close + 1..];
        }
        if self_closing {
            stack.last_mut().ok_or_else(bad)?.children.push(el);
        } else {
            stack.push(el);
        }
    }
    if stack.len() != 1 {
        return Err(bad());
    }
    stack.pop().ok_or_else(bad)
}

pub fn parse_als(bytes: &[u8]) -> Result<Song, String> {
    use std::io::Read;
    let mut xml = String::new();
    flate2::read::GzDecoder::new(bytes)
        .read_to_string(&mut xml)
        .map_err(|_| "That file is not a gzip-compressed Ableton Live Set".to_string())?;
    let doc = parse_xml(&xml)?;
    let root = doc
        .child("Ableton")
        .ok_or("The Ableton XML inside this file could not be parsed")?;
    let manual = root
        .find(&["MasterTrack", "Tempo", "Manual"])
        .or_else(|| root.find(&["Tempo", "Manual"]));
    let bpm = clamp(
        (manual.and_then(|m| m.num("Value")).unwrap_or(120.0) * 10.0).round() / 10.0,
        20.0,
        300.0,
    );
    let mut tracks = Vec::new();
    if let Some(container) = root.all("Tracks").first() {
        for (index, track) in container.all("MidiTrack").into_iter().enumerate() {
            let mut notes = Vec::new();
            for clip in track.all("MidiClip") {
                let clip_start = clip
                    .num("Time")
                    .or_else(|| clip.num("CurrentStart"))
                    .unwrap_or(0.0);
                for key in clip.all("KeyTrack") {
                    let pitch = key
                        .find(&["MidiKey"])
                        .and_then(|k| k.num("Value").or_else(|| k.num("Note")));
                    for ev in key.all("MidiNoteEvent") {
                        let Some(p) = pitch.or_else(|| ev.num("NoteId")) else {
                            continue;
                        };
                        let time = ev.num("Time").unwrap_or(0.0);
                        let dur = ev.num("Duration").unwrap_or(0.25);
                        let mut vel = ev.num("Velocity").unwrap_or(100.0);
                        if vel <= 1.0 {
                            vel *= 127.0;
                        }
                        notes.push(ExNote {
                            pitch: clamp(p.round(), 0.0, 127.0),
                            start: (clip_start + time) * 4.0,
                            len: (dur * 4.0).max(1.0 / 16.0),
                            vel: clamp(vel / 127.0, 0.05, 1.0),
                        });
                    }
                }
            }
            if !notes.is_empty() {
                notes.sort_by(|a, b| {
                    a.start
                        .total_cmp(&b.start)
                        .then(a.pitch.total_cmp(&b.pitch))
                });
                let value =
                    |path: &[&str]| track.find(path).and_then(|e| e.attr("Value")).unwrap_or("");
                let mut name = value(&["Name", "EffectiveName"]).trim().to_string();
                if name.is_empty() {
                    name = value(&["Name"]).trim().to_string();
                }
                if name.is_empty() {
                    name = format!("Live Track {}", index + 1);
                }
                tracks.push(ExTrack {
                    name,
                    program: None,
                    notes,
                });
            }
        }
    }
    let audio = root
        .all("Tracks")
        .first()
        .map_or(0, |t| t.all("AudioTrack").len());
    let mut warnings = Vec::new();
    if audio > 0 {
        warnings.push(format!(
            "{audio} audio track{} skipped (devices and audio do not translate)",
            if audio == 1 { "" } else { "s" }
        ));
    }
    if tracks.is_empty() {
        return Err("No MIDI notes were found in this Live Set".into());
    }
    Ok(Song {
        name: "Imported Live Set".into(),
        bpm,
        tracks,
        markers: Vec::new(),
        source: "als",
        warnings,
    })
}

/// Reads any supported song file by extension.
pub fn import(ext: &str, bytes: &[u8]) -> Result<Song, String> {
    match ext {
        "mid" | "midi" | "smf" => parse_midi(bytes),
        "als" => parse_als(bytes),
        "rpp" => parse_rpp(&String::from_utf8_lossy(bytes)),
        _ => Err("Unsupported file type".into()),
    }
}

/// The source's display name for the import message.
pub fn source_label(source: &str) -> &'static str {
    match source {
        "als" => "Ableton",
        "rpp" => "REAPER",
        _ => "MIDI",
    }
}
