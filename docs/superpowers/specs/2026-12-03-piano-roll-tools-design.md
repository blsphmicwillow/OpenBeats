# Piano roll power tools — design

Date: 2026-12-03. Status: decided by the builder under the owner's standing
instruction ("go into a long process of adding features"; more of what FL
Studio, Ableton and other DAWs have). Original implementation; no code or
assets from any other product.

## Intent

The piano roll edits one note at a time. Every mainstream DAW lets you select
many notes and transform them. This adds selection, a clipboard and a Tools
menu of note transformations.

## Goals

1. **Selection:**
   - Click selects a note.
   - Shift+click adds or removes a note.
   - Shift+drag on empty grid draws a selection box; a plain click on empty grid still draws a note.
   - Ctrl/Cmd+A selects all; Esc clears.
   - Dragging any selected note moves the whole selection; resizing one resizes all.
2. **Keyboard** (piano roll tab only; never when typing in a field):
   - Delete/Backspace deletes the selection.
   - Ctrl/Cmd+C, X and V copy, cut and paste. Paste lands at the playhead, or at the end of the selection when stopped.
   - Ctrl/Cmd+D duplicates the selection right after itself. This overrides "duplicate pattern" only while notes are selected.
   - ←/→ nudge by the snap; ↑/↓ transpose a semitone; Shift+↑/↓ transposes an octave.
3. **Tools menu.** Each tool works on the selection, or on every note when nothing is selected, and is one undo step:
   - Quantize (grid = current snap or 1/16; strength 100% / 50%; starts only).
   - Humanize (timing ±0.15 step and velocity ±10%, seeded randomness).
   - Legato: each note lasts until the next later start.
   - Chop into 1/16 pieces (or the snap size).
   - Glue: merge touching or overlapping notes of the same pitch.
   - Strum (each chord's notes 0.25 step apart, low to high).
   - Arpeggiate (up / down / up-down at 1/16 over each chord's length).
   - Flip horizontally (time) and flip vertically (pitch, around the selection's centre).
   - Velocity ramp (soft to loud, loud to soft).
   - Snap to scale: move out-of-key notes to the nearest note of the current key and scale.
4. **Ghost notes:** a toggle shows other channels' notes in the current pattern, faded and not clickable.

## Non-goals

- MIDI CC and pitch-bend lanes.
- Per-note slide/portamento.
- Multiple patterns open at once.

## Design

- `src/model/noteTools.ts` holds pure functions `(notes: Note[], ids: Set<string>, ...) => Note[]` that never mutate their input. Random tools take an `rng: () => number`.
- The store gets `applyNoteTool(channelId, transform: (notes: Note[]) => Note[])` (one undo step, current pattern) and a module-level note clipboard.
- `PianoRoll.tsx` keeps the selection as `Set<string>`.

## Testing

Vitest unit tests for every tool (exact expected notes), and for box selection and paste offsets.
