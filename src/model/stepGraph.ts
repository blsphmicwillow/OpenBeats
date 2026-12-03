/**
 * Step graph: per-step note velocity for a channel's steps in the rack. A step
 * holds the notes that start on it (often one, sometimes a chord).
 */

import type { Note } from './types';

export const MIN_GRAPH_VELOCITY = 0.02;

const onStep = (note: Note, step: number) => Math.abs(note.start - step) < 0.01;

/** The loudest velocity among notes starting on `step`, or null for an empty step. */
export function stepVelocity(notes: readonly Note[], step: number): number | null {
  let out: number | null = null;
  for (const note of notes) if (onStep(note, step)) out = Math.max(out ?? 0, note.vel);
  return out;
}

export function clampVelocity(vel: number): number {
  return Math.round(Math.max(MIN_GRAPH_VELOCITY, Math.min(1, vel)) * 1000) / 1000;
}

/** Sets every note on each given step to its velocity; empty steps stay empty. */
export function setStepVelocities(notes: Note[], points: readonly { step: number; vel: number }[]): Note[] {
  const byStep = new Map(points.map((p) => [p.step, clampVelocity(p.vel)]));
  return notes.map((note) => {
    for (const [step, vel] of byStep) if (onStep(note, step)) return { ...note, vel };
    return note;
  });
}

/** Points along a drag from one step to another, so a fast sweep leaves no gaps. */
export function paintLine(from: { step: number; vel: number }, to: { step: number; vel: number }) {
  const span = Math.abs(to.step - from.step);
  if (span === 0) return [{ step: to.step, vel: to.vel }];
  const dir = Math.sign(to.step - from.step);
  return Array.from({ length: span }, (_, i) => {
    const k = (i + 1) / span;
    return { step: from.step + dir * (i + 1), vel: from.vel + (to.vel - from.vel) * k };
  });
}
