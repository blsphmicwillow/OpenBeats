//! MIDI keyboard input: plays the selected channel, records into the current
//! pattern while Record is on and the transport rolls, and routes CC to MIDI
//! learn links. Ports are read with `midir`; messages reach the UI through a
//! channel drained every 10 ms.

use super::app::Studio;
use gpui::Context;
use openbeats_app::midi::{parse, MidiEvent, Take};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub struct MidiIn {
    _connections: Vec<midir::MidiInputConnection<()>>,
    rx: Receiver<Vec<u8>>,
    pub opened: Vec<String>,
}

const CLIENT: &str = "OpenBeats";

/// Names of the MIDI input ports.
pub fn ports() -> Vec<String> {
    let Ok(input) = midir::MidiInput::new(CLIENT) else {
        return Vec::new();
    };
    input
        .ports()
        .iter()
        .filter_map(|p| input.port_name(p).ok())
        .collect()
}

/// Opens one named port, or every port for an empty name.
pub fn open(name: &str) -> Result<MidiIn, String> {
    let (tx, rx) = channel();
    let probe = midir::MidiInput::new(CLIENT).map_err(|e| format!("MIDI is unavailable: {e}"))?;
    let mut connections = Vec::new();
    let mut opened = Vec::new();
    for port in probe.ports() {
        let Ok(port_name) = probe.port_name(&port) else {
            continue;
        };
        if !name.is_empty() && port_name != name {
            continue;
        }
        // `connect` consumes its client, so each port gets its own.
        let mut client = midir::MidiInput::new(CLIENT).map_err(|e| e.to_string())?;
        client.ignore(midir::Ignore::All);
        let tx = tx.clone();
        if let Ok(conn) = client.connect(
            &port,
            "openbeats-in",
            move |_, msg, _| {
                let _ = tx.send(msg.to_vec());
            },
            (),
        ) {
            connections.push(conn);
            opened.push(port_name);
        }
    }
    if !name.is_empty() && opened.is_empty() {
        return Err(format!("MIDI device \"{name}\" is not connected"));
    }
    Ok(MidiIn {
        _connections: connections,
        rx,
        opened,
    })
}

impl Studio {
    pub fn connect_midi(&mut self, name: &str, cx: &mut Context<Self>) {
        match open(name) {
            Ok(m) => {
                self.status = if m.opened.is_empty() {
                    self.tr("No MIDI input found")
                } else {
                    self.trf("MIDI input: {names}", &[("names", m.opened.join(", "))])
                };
                self.midi = Some(m);
                cx.spawn(async move |this, cx| loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(10))
                        .await;
                    let alive = this
                        .update(cx, |s, cx| {
                            let Some(m) = &s.midi else { return false };
                            let msgs: Vec<Vec<u8>> = m.rx.try_iter().collect();
                            for bytes in msgs {
                                if let Some(ev) = parse(&bytes) {
                                    s.handle_midi(ev, cx);
                                }
                            }
                            true
                        })
                        .unwrap_or(false);
                    if !alive {
                        break;
                    }
                })
                .detach();
            }
            Err(e) => self.status = e.into(),
        }
        cx.notify();
    }

    pub fn disconnect_midi(&mut self, cx: &mut Context<Self>) {
        self.midi = None;
        cx.notify();
    }

    /// The playhead as a fractional step, for recording played notes.
    fn position_steps(&self) -> f64 {
        let step_sec = 60.0 / self.project.bpm.max(1.0) / 4.0;
        let since = self.step_at.elapsed().as_secs_f64();
        self.step as f64 + (since / step_sec).min(0.999)
    }

    pub fn handle_midi(&mut self, ev: MidiEvent, cx: &mut Context<Self>) {
        if let MidiEvent::Cc {
            controller,
            value,
            channel,
        } = ev
        {
            self.handle_cc(controller, channel, value, cx);
            return;
        }
        let Some(channel) = self
            .selected_channel()
            .or_else(|| self.project.channels.first().map(|c| c.id.clone()))
        else {
            return;
        };
        match ev {
            MidiEvent::On { pitch, velocity } => {
                if let Some(ch) = openbeats_app::playback::channel_playback(&self.project, &channel)
                {
                    if self.engine().is_ok() {
                        if let Some(e) = &self.engine {
                            e.release_preview(pitch);
                            // Held until note off (or 30 s).
                            e.preview_note(ch, pitch, velocity as f32, 30.0);
                        }
                    }
                }
            }
            MidiEvent::Off { pitch } => {
                if let Some(e) = &self.engine {
                    e.release_preview(pitch);
                }
            }
            _ => {}
        }
        if !(self.recording && self.playing) {
            self.finish_take(cx);
            use openbeats_app::midi_capture::{Event, Kind};
            let kind = match ev {
                MidiEvent::On { pitch, velocity } => Some(Kind::On {
                    pitch,
                    vel: velocity,
                }),
                MidiEvent::Off { pitch } => Some(Kind::Off { pitch }),
                MidiEvent::Sustain { down } => Some(Kind::Pedal { down }),
                MidiEvent::Cc { .. } => None,
            };
            if let Some(kind) = kind {
                let step = self.playing.then(|| self.position_steps());
                let time = self.capture_epoch.elapsed().as_secs_f64();
                self.midi_capture.push(Event { kind, time, step });
                cx.notify();
            }
            return;
        }
        let at = self.position_steps();
        let take = self
            .take
            .get_or_insert_with(|| (Take::new(1.0), channel.clone(), false));
        let done = match ev {
            MidiEvent::On { pitch, velocity } => take.0.note_on(pitch, velocity, at),
            MidiEvent::Off { pitch } => take.0.note_off(pitch, at),
            MidiEvent::Sustain { down } => take.0.sustain(down, at),
            MidiEvent::Cc { .. } => Vec::new(),
        };
        self.write_take(done, cx);
    }

    /// Retrospective capture: writes the last phrase played (recorded or
    /// not) into the selected channel of the current pattern.
    pub fn capture_midi(&mut self, cx: &mut Context<Self>) {
        let phrase = openbeats_app::midi_capture::capture_notes(
            self.midi_capture.phrase(4.0),
            self.project.bpm,
            self.capture_epoch.elapsed().as_secs_f64(),
            1.0,
        );
        if phrase.notes.is_empty() {
            self.status = self.tr(
                "Nothing to capture yet. Play something on your MIDI or computer keyboard first.",
            );
            cx.notify();
            return;
        }
        let Some(channel) = self
            .selected_channel()
            .or_else(|| self.project.channels.first().map(|c| c.id.clone()))
        else {
            return;
        };
        let name = self
            .project
            .channels
            .iter()
            .find(|c| c.id == channel)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        let mut written = 0;
        self.edit(None, cx, |p| written = p.write_capture(&channel, &phrase));
        self.midi_capture.clear();
        self.status = self.trf(
            "Captured {count} notes into {channel}",
            &[("count", written.to_string()), ("channel", name)],
        );
    }

    /// The first write of a take is one undo step; later writes join it.
    fn write_take(
        &mut self,
        notes: Vec<openbeats_app::midi::RecordedNote>,
        cx: &mut Context<Self>,
    ) {
        let Some((_, channel, wrote)) = self.take.as_mut() else {
            return;
        };
        if notes.is_empty() {
            return;
        }
        let channel = channel.clone();
        let first = !*wrote;
        *wrote = true;
        if first {
            self.edit(None, cx, |p| p.write_take(&channel, &notes));
        } else {
            self.edit_quiet(cx, |p| p.write_take(&channel, &notes));
        }
    }

    fn handle_cc(&mut self, controller: u8, channel: u8, value: f64, cx: &mut Context<Self>) {
        if let Some(target) = self.midi_learn.take() {
            self.edit(None, cx, |p| {
                openbeats_app::midi::learn(p, controller, channel, &target)
            });
            self.status = self.trf(
                "Linked to {link}",
                &[("link", format!("CC {controller} · ch {}", channel + 1))],
            );
            return;
        }
        let key = format!("midi:{channel}:{controller}");
        let mut probe = self.project.clone();
        if openbeats_app::midi::apply_cc(&mut probe, controller, channel, value) {
            self.edit(Some(&key), cx, |p| {
                openbeats_app::midi::apply_cc(p, controller, channel, value);
            });
        }
    }

    pub fn finish_take(&mut self, cx: &mut Context<Self>) {
        let at = self.position_steps();
        if let Some(mut take) = self.take.take() {
            let notes = take.0.finish(at);
            self.take = Some(take);
            self.write_take(notes, cx);
        }
        self.take = None;
    }

    pub fn note_step_advanced(&mut self) {
        self.step_at = Instant::now();
    }
}
