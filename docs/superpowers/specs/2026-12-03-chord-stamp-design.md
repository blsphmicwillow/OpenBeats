# Chord stamps

## Goal

Sketch harmony fast: one click in the piano roll places a whole chord.

## Design

- src/model/chordStamp.ts is pure. `CHORD_STAMPS` lists fixed interval shapes
  plus two scale-built stamps (`key3`, `key7`).
- `stampPitches(stamp, pitch, keyRoot, scale)`:
  - Fixed shapes add their intervals to the clicked pitch.
  - Scale stamps snap the clicked pitch down onto the scale, then go up two
    scale degrees at a time (a third in a seven-note scale) until they have
    three or four notes.
  - With the scale set to Off, the scale stamps fall back to major and major
    seventh shapes.
  - Pitches outside 0..127 are dropped.
- PianoRoll: a "stamp" select next to key and scale. A grid click with a
  stamp calls the existing `addNotes`, so the chord is one undo step, and
  auditions every note.

## Tests

- chordStamp.test.ts: fixed shapes, diatonic triads in C major, sevenths in
  A minor, snapping a click off the scale, and the no-scale fallback.
- scripts/qa-chordstamp.mjs: one click in C major places three in-key notes
  stacked in thirds at one start, and one Undo removes them.
