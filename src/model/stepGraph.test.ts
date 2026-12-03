import { describe, expect, it } from 'vitest';
import { paintLine, setStepVelocities, stepVelocity } from './stepGraph';
import type { Note } from './types';

const note = (id: string, start: number, vel: number, pitch = 60): Note => ({ id, pitch, start, len: 1, vel });

describe('stepGraph', () => {
  it('reads the loudest note on a step, null when empty', () => {
    const notes = [note('a', 0, 0.5), note('b', 0, 0.9, 64), note('c', 4, 0.3)];
    expect(stepVelocity(notes, 0)).toBe(0.9);
    expect(stepVelocity(notes, 4)).toBe(0.3);
    expect(stepVelocity(notes, 2)).toBeNull();
  });

  it('sets every note on a step and clamps, leaving other steps alone', () => {
    const notes = [note('a', 0, 0.5), note('b', 0, 0.9, 64), note('c', 4, 0.3)];
    const out = setStepVelocities(notes, [
      { step: 0, vel: 1.4 },
      { step: 2, vel: 0.5 },
    ]);
    expect(out.map((n) => n.vel)).toEqual([1, 1, 0.3]);
    expect(setStepVelocities(notes, [{ step: 4, vel: -1 }])[2].vel).toBe(0.02);
    expect(notes[0].vel).toBe(0.5);
  });

  it('interpolates a drag across skipped steps', () => {
    expect(paintLine({ step: 0, vel: 0 }, { step: 4, vel: 1 })).toEqual([
      { step: 1, vel: 0.25 },
      { step: 2, vel: 0.5 },
      { step: 3, vel: 0.75 },
      { step: 4, vel: 1 },
    ]);
    expect(paintLine({ step: 3, vel: 1 }, { step: 1, vel: 0 }).map((p) => p.step)).toEqual([2, 1]);
    expect(paintLine({ step: 2, vel: 0.1 }, { step: 2, vel: 0.7 })).toEqual([{ step: 2, vel: 0.7 }]);
  });
});
