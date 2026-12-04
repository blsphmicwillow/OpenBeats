/**
 * Groove extraction and groove quantize. A groove is the timing and accent of
 * each 16th in a bar (or two), taken from notes someone played or from the
 * hits in an audio clip. Applying it moves notes to the nearest grid step plus
 * that step's lean, and scales their velocity by its accent.
 */
import { uid } from './defaults';
import type { Groove, GrooveSlot, Note } from './types';

export const MAX_OFFSET = 0.5;
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
const flat = (): GrooveSlot => ({ offset: 0, vel: 1 });

export interface GrooveHit {
  /** Position in steps (1/16 notes) from the start of the material. */
  step: number;
  /** 0..1 strength. */
  vel: number;
}

/** Built-in grooves: plain swing shapes that need no source material. */
export const PRESET_GROOVES: Groove[] = [
  { id: 'preset:swing-light', name: 'Swing 16 (light)', slots: swing(0.12) },
  { id: 'preset:swing-heavy', name: 'Swing 16 (heavy)', slots: swing(0.28) },
  { id: 'preset:laid-back', name: 'Laid back', slots: lean(0.08) },
  { id: 'preset:pushed', name: 'Pushed', slots: lean(-0.06) },
];

function swing(amount: number): GrooveSlot[] {
  return Array.from({ length: 16 }, (_, i) => ({ offset: i % 2 ? amount : 0, vel: i % 4 === 0 ? 1 : i % 2 ? 0.8 : 0.92 }));
}

function lean(amount: number): GrooveSlot[] {
  return Array.from({ length: 16 }, (_, i) => ({ offset: i % 4 === 0 ? amount / 2 : amount, vel: i % 4 === 0 ? 1 : 0.88 }));
}

/**
 * Averages where each 16th was actually hit. Hits more than half a step from
 * any grid line count for the nearest one. Slots nobody hit stay straight.
 * `length` is 16 or 32 slots; a source shorter than two bars gives 16.
 */
export function extractGroove(hits: GrooveHit[], name: string, length?: 16 | 32): Groove | null {
  if (hits.length < 2) return null;
  const end = Math.max(...hits.map((h) => h.step));
  const size = length ?? (end >= 24 ? 32 : 16);
  const sums = Array.from({ length: size }, () => ({ offset: 0, vel: 0, count: 0 }));
  for (const hit of hits) {
    const grid = Math.round(hit.step);
    const slot = ((grid % size) + size) % size;
    sums[slot].offset += clamp(hit.step - grid, -MAX_OFFSET, MAX_OFFSET);
    sums[slot].vel += clamp(hit.vel, 0, 1);
    sums[slot].count += 1;
  }
  const used = sums.filter((s) => s.count);
  const mean = used.reduce((a, s) => a + s.vel / s.count, 0) / used.length || 1;
  const slots = sums.map((s) =>
    s.count
      ? { offset: round(s.offset / s.count), vel: round(clamp(s.vel / s.count / mean, 0.1, 1.5)) }
      : flat(),
  );
  return { id: uid('gr'), name, slots };
}

const round = (v: number) => Math.round(v * 1000) / 1000;

export function grooveFromNotes(notes: Note[], name: string): Groove | null {
  if (!notes.length) return null;
  const from = Math.floor(Math.min(...notes.map((n) => n.start)) / 16) * 16;
  return extractGroove(
    notes.map((n) => ({ step: n.start - from, vel: n.vel })),
    name,
  );
}

/** Onsets in seconds (from the clip start) with their peak level, at `bpm`. */
export function grooveFromOnsets(onsets: { time: number; level: number }[], bpm: number, name: string): Groove | null {
  const stepSec = 60 / bpm / 4;
  const loudest = Math.max(...onsets.map((o) => o.level), 1e-9);
  return extractGroove(
    onsets.map((o) => ({ step: o.time / stepSec, vel: o.level / loudest })),
    name,
  );
}

/**
 * Groove quantize: each selected note goes to its nearest step plus the
 * groove's lean there, `amount` of the way (0..1), and its velocity is scaled
 * by the groove's accent by the same amount. Lengths are kept.
 */
export function applyGroove(notes: Note[], ids: Set<string>, groove: Groove, amount = 1): Note[] {
  const k = clamp(amount, 0, 1);
  const size = groove.slots.length || 16;
  return notes.map((note) => {
    if (!ids.has(note.id)) return { ...note };
    const grid = Math.round(note.start);
    const slot = groove.slots[((grid % size) + size) % size] ?? flat();
    const target = Math.max(0, grid + slot.offset);
    return {
      ...note,
      start: round(note.start + (target - note.start) * k),
      vel: clamp(note.vel * (1 + (slot.vel - 1) * k), 0.05, 1),
    };
  });
}

/** Drops malformed grooves from a loaded project. */
export function normalizeGrooves(input: unknown): Groove[] | undefined {
  if (!Array.isArray(input)) return undefined;
  const out = input.flatMap((g): Groove[] => {
    if (!g || typeof g !== 'object') return [];
    const raw = g as Partial<Groove>;
    if (typeof raw.id !== 'string' || !Array.isArray(raw.slots) || ![16, 32].includes(raw.slots.length)) return [];
    const slots = raw.slots.map((s) => ({
      offset: clamp(Number(s?.offset) || 0, -MAX_OFFSET, MAX_OFFSET),
      vel: clamp(Number(s?.vel) || 1, 0.1, 1.5),
    }));
    return [{ id: raw.id, name: typeof raw.name === 'string' ? raw.name : 'Groove', slots }];
  });
  return out.length ? out : undefined;
}
