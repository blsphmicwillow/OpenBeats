/**
 * Chord stamps for the piano roll: one click places a whole chord. Fixed
 * shapes stack the same intervals on any root; the "in key" stamps stack
 * thirds from the selected scale, so every degree gets its own diatonic chord.
 */

export interface ChordStamp {
  id: string;
  name: string;
  /** Semitones above the clicked note; empty for the scale-built stamps. */
  intervals: number[];
  /** Notes stacked in thirds from the scale (3 = triad, 4 = seventh). */
  scaleNotes?: number;
}

export const CHORD_STAMPS: ChordStamp[] = [
  { id: 'off', name: 'Single note', intervals: [0] },
  { id: 'key3', name: 'Triad in key', intervals: [], scaleNotes: 3 },
  { id: 'key7', name: 'Seventh in key', intervals: [], scaleNotes: 4 },
  { id: 'maj', name: 'Major', intervals: [0, 4, 7] },
  { id: 'min', name: 'Minor', intervals: [0, 3, 7] },
  { id: 'dim', name: 'Diminished', intervals: [0, 3, 6] },
  { id: 'aug', name: 'Augmented', intervals: [0, 4, 8] },
  { id: 'sus2', name: 'Sus2', intervals: [0, 2, 7] },
  { id: 'sus4', name: 'Sus4', intervals: [0, 5, 7] },
  { id: 'maj7', name: 'Major 7', intervals: [0, 4, 7, 11] },
  { id: 'min7', name: 'Minor 7', intervals: [0, 3, 7, 10] },
  { id: 'dom7', name: 'Dominant 7', intervals: [0, 4, 7, 10] },
  { id: 'add9', name: 'Add 9', intervals: [0, 4, 7, 14] },
  { id: 'min9', name: 'Minor 9', intervals: [0, 3, 7, 10, 14] },
  { id: 'power', name: 'Power (5th)', intervals: [0, 7, 12] },
  { id: 'octave', name: 'Octave', intervals: [0, 12] },
];

export function chordStamp(id: string): ChordStamp {
  return CHORD_STAMPS.find((stamp) => stamp.id === id) ?? CHORD_STAMPS[0];
}

/**
 * Pitches the stamp places on `pitch`. Scale stamps snap the clicked note down
 * into the scale first, then stack every other scale degree above it. With no
 * scale they fall back to a major or major-seventh shape.
 */
export function stampPitches(stamp: ChordStamp, pitch: number, keyRoot: number, scale: readonly number[]): number[] {
  if (!stamp.scaleNotes) return stamp.intervals.map((i) => pitch + i).filter((p) => p >= 0 && p <= 127);
  if (!scale.length) {
    const fallback = stamp.scaleNotes >= 4 ? [0, 4, 7, 11] : [0, 4, 7];
    return fallback.map((i) => pitch + i).filter((p) => p <= 127);
  }
  const degrees = [...scale].sort((a, b) => a - b);
  // Snap down to the nearest scale degree at or below the clicked pitch.
  let start = pitch;
  while (!degrees.includes((((start - keyRoot) % 12) + 12) % 12)) start -= 1;
  const out = [start];
  let current = start;
  let degree = degrees.indexOf((((start - keyRoot) % 12) + 12) % 12);
  while (out.length < stamp.scaleNotes) {
    // Up two scale steps (a third in a seven-note scale).
    for (let k = 0; k < 2; k++) {
      const next = (degree + 1) % degrees.length;
      const gap = (degrees[next] - degrees[degree] + 12) % 12 || 12;
      current += gap;
      degree = next;
    }
    out.push(current);
  }
  return out.filter((p) => p >= 0 && p <= 127);
}
