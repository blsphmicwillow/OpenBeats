# MIDI learn

## Goal

Drive mixer and channel controls from a hardware MIDI controller's knobs and
faders, set up by right-clicking the control and moving the hardware.

## Design

- `parseMidi` now returns `{ type: 'cc', controller, value 0..1, channel }`
  for every control change except CC 64, which stays the sustain pedal.
- src/model/midiLearn.ts is pure: `MidiTarget` (strip gain or pan, channel
  gain, pan or tone), `MidiLink { controller, midiChannel, target }`,
  `learnLink` (one controller per target and one target per controller),
  `ccToValue` (maps 0..1 onto the control's range; CC 64 is exact centre pan)
  and `normalizeMidiLinks`, which drops malformed links and links to strips or
  channels that no longer exist.
- Links live in `project.midiLinks` because their targets are this project's
  strips and channels.
- `ui.midiLearn` holds the control waiting for a controller. In the store,
  `handleMidiEvent` sends CC events to `handleMidiCc`, which finishes learning
  or calls `updateStrip` / `updateChannel` with a per-CC coalesce key, so a
  sweep is one undo step.
- `Knob` and `Fader` take an optional `midi` target. `useMidiLearn` adds the
  right-click menu (Link / Cancel / Remove) and the `midi-learning` /
  `midi-linked` classes.

## Tests

- midi.test.ts: CC parsing.
- midiLearn.test.ts: value mapping, link uniqueness, normalisation.
- store.midilearn.test.ts: learn, drive, channel filtering, undo coalescing,
  a save round trip and unlinking.
- scripts/qa-midilearn.mjs: right-click → learn → CC → the fader moves.
