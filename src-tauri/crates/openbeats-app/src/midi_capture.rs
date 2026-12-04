//! Retrospective MIDI capture (`src/model/midiCapture.ts`): every note played
//! outside a recording is remembered, so a good idea can still be kept.
//! Capture turns the last phrase (everything since a pause of a few seconds
//! with no key held) into notes. Played while the transport rolled, notes
//! keep their positions; played while stopped, the phrase starts on step 0
//! and seconds become steps at the project tempo.

use crate::midi::{RecordedNote, Take};
use crate::model::{Project, STEPS_PER_BAR};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    On { pitch: u8, vel: f64 },
    Off { pitch: u8 },
    Pedal { down: bool },
}

/// One remembered event: `time` in seconds, `step` the playhead (None when
/// the transport was stopped).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub kind: Kind,
    pub time: f64,
    pub step: Option<f64>,
}

pub struct Buffer {
    events: Vec<Event>,
    max_events: usize,
    max_age: f64,
}

impl Default for Buffer {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            max_events: 4000,
            max_age: 300.0,
        }
    }
}

impl Buffer {
    pub fn push(&mut self, event: Event) {
        self.events.push(event);
        let oldest = event.time - self.max_age;
        let len = self.events.len();
        let drop = self
            .events
            .iter()
            .enumerate()
            .take_while(|(i, e)| len - i > self.max_events || e.time < oldest)
            .count();
        self.events.drain(..drop);
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }

    /// Note-ons remembered (what the Capture button counts).
    pub fn notes(&self) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(e.kind, Kind::On { .. }))
            .count()
    }

    /// The events after the most recent pause longer than `gap` seconds
    /// during which no key was held, starting with a key going down.
    pub fn phrase(&self, gap: f64) -> &[Event] {
        let mut held = std::collections::BTreeSet::new();
        let mut start = 0;
        let mut last = f64::NEG_INFINITY;
        for (i, e) in self.events.iter().enumerate() {
            match e.kind {
                Kind::On { pitch, .. } => {
                    if held.is_empty() && e.time - last > gap {
                        start = i;
                    }
                    held.insert(pitch);
                }
                Kind::Off { pitch } => {
                    held.remove(&pitch);
                }
                Kind::Pedal { .. } => {}
            }
            last = e.time;
        }
        let out = &self.events[start..];
        match out.iter().position(|e| matches!(e.kind, Kind::On { .. })) {
            Some(first) => &out[first..],
            None => &[],
        }
    }
}

pub struct Phrase {
    pub notes: Vec<RecordedNote>,
    /// Every note was played while the transport rolled.
    pub rolling: bool,
    /// Last note end, in steps.
    pub length: f64,
}

/// `captureNotes`: `now` closes keys still held; `snap` in steps (0 = off).
pub fn capture_notes(events: &[Event], bpm: f64, now: f64, snap: f64) -> Phrase {
    let Some(t0) = events
        .iter()
        .find(|e| matches!(e.kind, Kind::On { .. }))
        .map(|e| e.time)
    else {
        return Phrase {
            notes: Vec::new(),
            rolling: false,
            length: 0.0,
        };
    };
    let rolling = events.iter().all(|e| e.step.is_some());
    let step_sec = 60.0 / bpm.max(1.0) / 4.0;
    let at = |e: &Event| {
        if rolling {
            e.step.unwrap_or(0.0)
        } else {
            (e.time - t0) / step_sec
        }
    };
    let mut take = Take::new(snap);
    let mut notes = Vec::new();
    for e in events {
        notes.extend(match e.kind {
            Kind::On { pitch, vel } => take.note_on(pitch, vel, at(e)),
            Kind::Off { pitch } => take.note_off(pitch, at(e)),
            Kind::Pedal { down } => take.sustain(down, at(e)),
        });
    }
    let end = if rolling {
        events.last().and_then(|e| e.step).unwrap_or(0.0)
    } else {
        (now - t0) / step_sec
    };
    let latest = notes.iter().map(|n| n.start).fold(end, f64::max);
    notes.extend(take.finish(latest));
    for n in &mut notes {
        if n.len <= 0.0 {
            n.len = if snap > 0.0 { snap } else { 0.25 };
        }
    }
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    let length = notes.iter().map(|n| n.start + n.len).fold(0.0, f64::max);
    Phrase {
        notes,
        rolling,
        length,
    }
}

impl Project {
    /// Writes a captured phrase into `channel` of the current pattern. A
    /// phrase played while stopped grows the pattern to hold it (up to 8
    /// bars); a rolling one wraps into the pattern. Returns notes written.
    pub fn write_capture(&mut self, channel: &str, phrase: &Phrase) -> usize {
        if !phrase.rolling {
            let need = ((phrase.length / STEPS_PER_BAR as f64).ceil() as u32).min(8);
            if let Some(p) = self.current_pattern_mut() {
                p.bars = p.bars.max(need);
            }
        }
        let length = self.pattern_steps(&self.current_pattern).max(1) as f64;
        let keep: Vec<RecordedNote> = phrase
            .notes
            .iter()
            .filter(|n| phrase.rolling || n.start < length)
            .cloned()
            .collect();
        self.write_take(channel, &keep);
        keep.len()
    }
}
