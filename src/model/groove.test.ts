import { describe, expect, it } from 'vitest';
import { applyGroove, extractGroove, grooveFromNotes, grooveFromOnsets, normalizeGrooves, PRESET_GROOVES } from './groove';
import type { Note } from './types';

const note = (id: string, start: number, vel = 0.8): Note => ({ id, pitch: 60, start, len: 1, vel });

describe('groove extraction', () => {
  it('averages each 16th’s lean and accent across bars', () => {
    // Off-beat 16ths played late (+0.2), downbeats loud.
    const hits = [0, 1, 2, 3, 16, 17, 18, 19].map((s) => ({ step: s + (s % 2 ? 0.2 : 0), vel: s % 4 === 0 ? 1 : 0.5 }));
    const g = extractGroove(hits, 'Test')!;
    expect(g.slots).toHaveLength(16);
    expect(g.slots[1].offset).toBeCloseTo(0.2);
    expect(g.slots[0].offset).toBe(0);
    expect(g.slots[0].vel).toBeGreaterThan(g.slots[1].vel);
    // Unplayed slots stay straight.
    expect(g.slots[9]).toEqual({ offset: 0, vel: 1 });
  });

  it('uses two bars when the material is long enough, and needs two hits', () => {
    expect(extractGroove([{ step: 0, vel: 1 }], 'x')).toBeNull();
    expect(extractGroove([{ step: 0, vel: 1 }, { step: 30, vel: 1 }], 'x')!.slots).toHaveLength(32);
  });

  it('takes the groove of notes from the bar they start in', () => {
    const g = grooveFromNotes([note('a', 32), note('b', 33.25)], 'Notes')!;
    expect(g.slots[1].offset).toBeCloseTo(0.25);
  });

  it('turns audio onsets into steps at the project tempo', () => {
    // 120 BPM: a 16th is 0.125 s. A hit at 0.15 s is step 1.2.
    const g = grooveFromOnsets([{ time: 0, level: 1 }, { time: 0.15, level: 0.5 }], 120, 'Audio')!;
    expect(g.slots[1].offset).toBeCloseTo(0.2);
    expect(g.slots[1].vel).toBeLessThan(1);
  });
});

describe('groove quantize', () => {
  const groove = extractGroove(
    [{ step: 0, vel: 1 }, { step: 1.2, vel: 0.5 }],
    'Swingy',
  )!;

  it('moves notes to the grid plus the groove, by amount, and keeps lengths', () => {
    const notes = [note('a', 0.1), note('b', 0.9), note('c', 17.1)];
    const out = applyGroove(notes, new Set(['a', 'b', 'c']), groove, 1);
    expect(out.map((n) => n.start)).toEqual([0, 1.2, 17.2]);
    expect(out.every((n) => n.len === 1)).toBe(true);
    const half = applyGroove(notes, new Set(['b']), groove, 0.5);
    expect(half[1].start).toBeCloseTo(1.05);
    expect(half[0].start).toBe(0.1);
  });

  it('scales velocity by the accent, within range', () => {
    const out = applyGroove([note('a', 1, 0.8)], new Set(['a']), groove, 1);
    expect(out[0].vel).toBeLessThan(0.8);
    expect(out[0].vel).toBeGreaterThanOrEqual(0.05);
  });

  it('presets are one bar and straight on the downbeat', () => {
    for (const g of PRESET_GROOVES) {
      expect(g.slots).toHaveLength(16);
      expect(Math.abs(g.slots[0].offset)).toBeLessThan(0.1);
    }
  });

  it('drops malformed saved grooves', () => {
    expect(normalizeGrooves(undefined)).toBeUndefined();
    expect(normalizeGrooves([{ id: 'x', slots: [1, 2] }])).toBeUndefined();
    const ok = normalizeGrooves([{ id: 'g', name: 'G', slots: Array.from({ length: 16 }, () => ({ offset: 9, vel: 'a' })) }])!;
    expect(ok[0].slots[0]).toEqual({ offset: 0.5, vel: 1 });
  });
});
