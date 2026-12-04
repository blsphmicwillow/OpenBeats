//! Computer-keyboard notes (`KEY_TO_SEMITONE` in `keymapLabels.ts`): two
//! rows of keys play the selected channel from its root, like a MIDI
//! keyboard, so they preview, record and feed MIDI capture the same way.

use super::app::Studio;
use gpui::{Context, KeyDownEvent, KeyUpEvent};
use openbeats_app::midi::MidiEvent;

/// Semitones above the channel root for each key (US layout positions).
pub fn semitone(key: &str) -> Option<u8> {
    Some(match key {
        "z" => 0,
        "s" => 1,
        "x" => 2,
        "d" => 3,
        "c" => 4,
        "v" => 5,
        "g" => 6,
        "b" => 7,
        "h" => 8,
        "n" => 9,
        "j" => 10,
        "m" => 11,
        "," | "q" => 12,
        "2" => 13,
        "w" => 14,
        "3" => 15,
        "e" => 16,
        "r" => 17,
        "5" => 18,
        "t" => 19,
        "6" => 20,
        "y" => 21,
        "7" => 22,
        "u" => 23,
        "i" => 24,
        "9" => 25,
        "o" => 26,
        "0" => 27,
        "p" => 28,
        _ => return None,
    })
}

/// Keys the web keymap gives an action first (record `r`, metronome `c`).
const ACTION_KEYS: [&str; 2] = ["r", "c"];

impl Studio {
    fn note_keys_live(&self) -> bool {
        self.text_edit.is_none()
            && !self.show_settings
            && !self.show_help
            && self.tour_step.is_none()
            && self.open_menu.is_none()
    }

    fn key_pitch(&self, key: &str) -> Option<u8> {
        if ACTION_KEYS.contains(&key) {
            return None;
        }
        let semi = semitone(key)?;
        let id = self
            .selected_channel()
            .or_else(|| self.project.channels.first().map(|c| c.id.clone()))?;
        let root = self.project.channel(&id)?.root;
        Some((root + semi as f64).clamp(0.0, 127.0) as u8)
    }

    /// Returns true when the key played a note.
    pub(crate) fn note_key_down(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let m = &ev.keystroke.modifiers;
        if m.control || m.platform || m.alt || !self.note_keys_live() {
            return false;
        }
        let key = ev.keystroke.key.to_lowercase();
        let Some(pitch) = self.key_pitch(&key) else {
            return false;
        };
        if !ev.is_held && self.held_keys.insert(key, pitch).is_none() {
            self.handle_midi(
                MidiEvent::On {
                    pitch,
                    velocity: 0.9,
                },
                cx,
            );
        }
        true
    }

    pub(crate) fn note_key_up(&mut self, ev: &KeyUpEvent, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.to_lowercase();
        if let Some(pitch) = self.held_keys.remove(&key) {
            self.handle_midi(MidiEvent::Off { pitch }, cx);
        }
    }
}
