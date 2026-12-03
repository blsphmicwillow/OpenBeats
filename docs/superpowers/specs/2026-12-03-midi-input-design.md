# MIDI keyboard input — design

Date: 2026-12-03. Status: decided by the builder under the owner's standing
instruction to keep adding DAW features.

## Intent

Every DAW plays and records from a MIDI keyboard. OpenBeats only had the
QWERTY keys, and those write one-step notes.

## Goals

1. **Settings → MIDI:**
   - Turn MIDI input on or off (default on).
   - Pick a device (default "All inputs").
   - See the connected devices.
   - Choose whether recorded notes snap to the grid (default on).
2. **Playing:** a note-on auditions the selected channel at the played velocity and holds until note-off, in both engines. The sustain pedal (CC 64) holds released notes until the pedal lifts.
3. **Recording:** while Record is armed and the transport plays, every played note is written to the current pattern of the selected channel. It keeps its real length and velocity, and is optionally snapped to the grid (start snapped; length at least one snap unit). It is one undo step per note, coalesced into one step per take.
4. **Status:** the hint bar names the device that connected.

## Non-goals

- MIDI learn (mapping knobs to controllers).
- MIDI output.
- MPE.
- Recording pitch bend or CC.

## Design

- **Pure module `src/lib/midi.ts`:**
  - `parseMidi(bytes)` returns `{ type: 'on' | 'off' | 'sustain', pitch?, velocity?, down? } | null`. A note-on with velocity 0 counts as note-off. All 16 MIDI channels are accepted.
  - `MidiTake` collects note-ons and note-offs with the pedal state and emits finished notes `{ pitch, start, len, vel }` in steps.
- **Two input backends** behind one interface, `MidiBackend { list(): Promise<string[]>; open(device | null, onMessage): Promise<() => void> }`:
  - **Desktop:** Rust `midir` in the Tauri app (`src-tauri/src/midi_commands.rs`), with commands `midi_inputs` / `midi_open` / `midi_close` and an `openbeats://midi` event carrying the raw bytes. WebKitGTK and WKWebView have no Web MIDI, so this is the only way on Linux and macOS.
  - **Browser:** `navigator.requestMIDIAccess`.
- **Held auditions:**
  - Native: `EngineCommand::PreviewNote` gains `hold: bool`. A held note lasts up to 30 s until `EngineCommand::PreviewNoteOff(pitch)` releases voices of that pitch through their envelope release.
  - Web: the preview voice plays into a per-note gain node that ramps down over the channel's release on note-off.
- **Position:** `transportPositionSteps()` returns the fractional playhead. On Web Audio it uses the audio clock; on native it is the last polled step plus the time since that poll.

## Testing

- `parseMidi` and `MidiTake` unit tests: running status not needed (Web MIDI and midir deliver complete messages), pedal holds, overlapping same-pitch notes, and snap.
- A Rust test that releasing a held voice ends it after its release time.
- A store test that a take records notes as one undo step.
