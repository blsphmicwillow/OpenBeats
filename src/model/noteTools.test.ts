import { describe, expect, it } from 'vitest';
import type { Note } from './types';
import {
  arpeggiate,
  chopNotes,
  copyNotes,
  duplicateNotes,
  flipPitch,
  flipTime,
  glueNotes,
  humanize,
  legato,
  notesInBox,
  pasteNotes,
  quantize,
  snapToScale,
  strum,
  transposeNotes,
  nudgeNotes,
  velocityRamp,
} from './noteTools';

const n = (id: string, pitch: number, start: number, len = 1, vel = 0.8): Note => ({ id, pitch, start, len, vel });
const all = (notes: Note[]) => new Set(notes.map((x) => x.id));
const shape = (notes: Note[]) =>
  notes
    .map(({ pitch, start, len, vel }) => ({ pitch, start: +start.toFixed(4), len: +len.toFixed(4), vel: +vel.toFixed(4) }))
    .sort((a, b) => a.start - b.start || a.pitch - b.pitch);

describe('note tools', () => {
  it('quantize moves starts to the grid at full and half strength, only selected', () => {
    const notes = [n('a', 60, 1.3), n('b', 62, 2.6), n('c', 64, 5.4)];
    const full = quantize(notes, new Set(['a', 'b']), 1, 1);
    expect(full.map((x) => x.start)).toEqual([1, 3, 5.4]);
    const half = quantize(notes, all(notes), 1, 0.5);
    expect(half.map((x) => +x.start.toFixed(2))).toEqual([1.15, 2.8, 5.2]);
    expect(notes[0].start).toBe(1.3);
  });

  it('humanize is bounded, seeded and keeps velocity in range', () => {
    const notes = [n('a', 60, 4, 1, 0.98), n('b', 62, 0, 1, 0.05)];
    let i = 0;
    const seq = [1, 1, 0, 0];
    const out = humanize(notes, all(notes), { timing: 0.15, velocity: 0.1 }, () => seq[i++ % 4]);
    expect(out[0].start).toBeCloseTo(4.15);
    expect(out[0].vel).toBe(1);
    expect(out[1].start).toBe(0);
    expect(out[1].vel).toBeCloseTo(0.05);
  });

  it('legato extends each note to the next later start and leaves the last one', () => {
    const notes = [n('a', 60, 0, 1), n('b', 64, 0, 1), n('c', 67, 4, 1), n('d', 60, 6, 3)];
    expect(legato(notes, all(notes)).map((x) => x.len)).toEqual([4, 4, 2, 3]);
  });

  it('chop splits notes into pieces and keeps the remainder', () => {
    const out = chopNotes([n('a', 60, 2, 2.5, 0.7)], new Set(['a']), 1);
    expect(shape(out)).toEqual([
      { pitch: 60, start: 2, len: 1, vel: 0.7 },
      { pitch: 60, start: 3, len: 1, vel: 0.7 },
      { pitch: 60, start: 4, len: 0.5, vel: 0.7 },
    ]);
    expect(new Set(out.map((x) => x.id)).size).toBe(3);
  });

  it('glue merges touching or overlapping same-pitch notes only', () => {
    const notes = [n('a', 60, 0, 1), n('b', 60, 1, 1), n('c', 60, 1.5, 2), n('d', 62, 1, 1), n('e', 60, 6, 1)];
    expect(shape(glueNotes(notes, all(notes)))).toEqual([
      { pitch: 60, start: 0, len: 3.5, vel: 0.8 },
      { pitch: 62, start: 1, len: 1, vel: 0.8 },
      { pitch: 60, start: 6, len: 1, vel: 0.8 },
    ]);
  });

  it('strum offsets chord notes low to high and shortens them to keep the end', () => {
    const notes = [n('c', 67, 0, 4), n('a', 60, 0, 4), n('b', 64, 0, 4), n('solo', 50, 8, 1)];
    const out = strum(notes, all(notes), 0.25);
    const byId = Object.fromEntries(out.map((x) => [x.id, x]));
    expect([byId.a.start, byId.b.start, byId.c.start]).toEqual([0, 0.25, 0.5]);
    expect(byId.c.start + byId.c.len).toBe(4);
    expect(byId.solo.start).toBe(8);
  });

  it('arpeggiate turns a chord into a sequence over its length', () => {
    const chord = [n('a', 60, 0, 4), n('b', 64, 0, 4), n('c', 67, 0, 4)];
    expect(shape(arpeggiate(chord, all(chord), 'up', 1)).map((x) => x.pitch)).toEqual([60, 64, 67, 60]);
    expect(shape(arpeggiate(chord, all(chord), 'down', 1)).map((x) => x.pitch)).toEqual([67, 64, 60, 67]);
    expect(shape(arpeggiate(chord, all(chord), 'updown', 1)).map((x) => x.pitch)).toEqual([60, 64, 67, 64]);
    expect(shape(arpeggiate(chord, all(chord), 'up', 1)).every((x) => x.len === 1)).toBe(true);
  });

  it('flips time within the selection span and pitch around its centre', () => {
    const notes = [n('a', 60, 0, 1), n('b', 64, 2, 2)];
    expect(shape(flipTime(notes, all(notes)))).toEqual([
      { pitch: 64, start: 0, len: 2, vel: 0.8 },
      { pitch: 60, start: 3, len: 1, vel: 0.8 },
    ]);
    expect(flipPitch(notes, all(notes)).map((x) => x.pitch)).toEqual([64, 60]);
  });

  it('velocity ramp goes from soft to loud in time order', () => {
    const notes = [n('b', 60, 4), n('a', 60, 0), n('c', 60, 8)];
    const out = velocityRamp(notes, all(notes), 0.2, 1);
    expect(Object.fromEntries(out.map((x) => [x.id, +x.vel.toFixed(2)]))).toEqual({ a: 0.2, b: 0.6, c: 1 });
  });

  it('snaps out-of-key notes to the nearest scale note', () => {
    const minorA = [0, 2, 3, 5, 7, 8, 10];
    const notes = [n('a', 70, 0), n('b', 69, 0), n('c', 61, 0)];
    // A minor root = 9: A# (70) → A (69) or B (71): nearest down wins ties; C# (61) → C (60) or D (62).
    expect(snapToScale(notes, all(notes), 9, minorA).map((x) => x.pitch)).toEqual([69, 69, 60]);
  });

  it('transposes and nudges only the selection, clamped', () => {
    const notes = [n('a', 127, 0), n('b', 60, 0.5)];
    expect(transposeNotes(notes, all(notes), 12).map((x) => x.pitch)).toEqual([127, 72]);
    expect(nudgeNotes(notes, new Set(['b']), -1).map((x) => x.start)).toEqual([0, 0]);
  });

  it('box selection finds notes overlapping the box', () => {
    const notes = [n('a', 60, 0, 2), n('b', 62, 4, 1), n('c', 70, 1, 1)];
    expect([...notesInBox(notes, { fromStep: 1, toStep: 4.5, lowPitch: 59, highPitch: 63 })].sort()).toEqual(['a', 'b']);
  });

  it('copy and paste keep relative timing and land at the target with new ids', () => {
    const notes = [n('a', 60, 4, 1), n('b', 64, 6, 1), n('c', 50, 0)];
    const clip = copyNotes(notes, new Set(['a', 'b']));
    expect(clip).toEqual([
      { pitch: 60, start: 0, len: 1, vel: 0.8 },
      { pitch: 64, start: 2, len: 1, vel: 0.8 },
    ]);
    const { notes: pasted, ids } = pasteNotes(notes, clip, 16);
    expect(pasted.length).toBe(5);
    expect(shape(pasted.filter((x) => ids.has(x.id)))).toEqual([
      { pitch: 60, start: 16, len: 1, vel: 0.8 },
      { pitch: 64, start: 18, len: 1, vel: 0.8 },
    ]);
  });

  it('duplicate places a copy right after the selection', () => {
    const notes = [n('a', 60, 4, 2), n('b', 64, 6, 2)];
    const { notes: out, ids } = duplicateNotes(notes, all(notes));
    expect(shape(out.filter((x) => ids.has(x.id))).map((x) => x.start)).toEqual([8, 10]);
  });
});
