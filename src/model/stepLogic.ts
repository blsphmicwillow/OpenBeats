import type { Note, Pattern } from './types';

/**
 * Step logic: per-note chance, ratchets and trig conditions.
 *
 * Everything here is deterministic. Whether a chance step plays on a loop is
 * a hash of (project seed, note id, loop key), so live playback, the native
 * engine and every export hear the same take. Change the seed to re-roll.
 */

export const RATCHET_MAX = 8;
export const CHANCE_PRESETS = [1, 0.75, 0.5, 0.25, 0.1] as const;
export const CONDITION_PRESETS: { n: number; of: number }[] = [
  { n: 1, of: 2 },
  { n: 2, of: 2 },
  { n: 1, of: 4 },
  { n: 2, of: 4 },
  { n: 3, of: 4 },
  { n: 4, of: 4 },
  { n: 1, of: 8 },
  { n: 8, of: 8 },
];

/** 32-bit FNV-1a over a string, mixed down to [0, 1). */
export function hash01(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  // Final avalanche so neighbouring keys do not correlate.
  h ^= h >>> 16;
  h = Math.imul(h, 0x85ebca6b);
  h ^= h >>> 13;
  h = Math.imul(h, 0xc2b2ae35);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}

export function noteChance(note: Note): number {
  const c = Number(note.chance);
  return Number.isFinite(c) ? Math.max(0, Math.min(1, c)) : 1;
}

export function noteRatchet(note: Note): number {
  const r = Math.round(Number(note.ratchet));
  return Number.isFinite(r) ? Math.max(1, Math.min(RATCHET_MAX, r)) : 1;
}

export function noteCondition(note: Note): { n: number; of: number } | null {
  const of = Math.round(Number(note.cond?.of));
  const n = Math.round(Number(note.cond?.n));
  if (!Number.isFinite(of) || !Number.isFinite(n) || of < 2) return null;
  return { n: Math.max(1, Math.min(of, n)), of: Math.min(16, of) };
}

export function hasStepLogic(note: Note): boolean {
  return noteChance(note) < 1 || noteRatchet(note) > 1 || noteCondition(note) !== null;
}

export function patternHasStepLogic(pattern: Pattern | undefined): boolean {
  if (!pattern) return false;
  return Object.values(pattern.notes).some((list) => (list ?? []).some(hasStepLogic));
}

/**
 * Does `note` play on this loop? `iteration` counts loops of its pattern from
 * 0; `key` tells copies of the pattern apart (a clip id, or '' for the
 * pattern itself), so two clips of one pattern can roll differently.
 */
export function notePlays(note: Note, iteration: number, seed: number, key = ''): boolean {
  const cond = noteCondition(note);
  if (cond && (((iteration % cond.of) + cond.of) % cond.of) + 1 !== cond.n) return false;
  const chance = noteChance(note);
  if (chance >= 1) return true;
  if (chance <= 0) return false;
  return hash01(`${seed}|${key}|${note.id}|${iteration}`) < chance;
}

/**
 * The notes that sound on one loop: conditions and chance filter, ratchets
 * split a note into equal retriggers inside its length. Notes without step
 * logic come back as they are.
 */
export function resolveNotes(notes: Note[], iteration: number, seed: number, key = ''): Note[] {
  if (!notes.some(hasStepLogic)) return notes;
  const out: Note[] = [];
  for (const note of notes) {
    if (!notePlays(note, iteration, seed, key)) continue;
    const ratchet = noteRatchet(note);
    if (ratchet === 1) {
      out.push(note);
      continue;
    }
    const len = note.len / ratchet;
    for (let k = 0; k < ratchet; k++) {
      out.push({ ...note, id: `${note.id}~${k}`, start: note.start + k * len, len, ratchet: 1 });
    }
  }
  return out;
}

function gcd(a: number, b: number): number {
  return b ? gcd(b, a % b) : a;
}

/**
 * How many loops the native engine needs unrolled for the pattern to sound
 * as it does live: the least common multiple of its condition cycles, at
 * least 8 when chance is in play, at most 64.
 */
export function unrollLoops(pattern: Pattern | undefined): number {
  if (!pattern) return 1;
  let loops = 1;
  for (const list of Object.values(pattern.notes)) {
    for (const note of list ?? []) {
      const cond = noteCondition(note);
      if (cond) loops = (loops * cond.of) / gcd(loops, cond.of);
      if (noteChance(note) < 1) loops = (loops * 8) / gcd(loops, 8);
    }
  }
  return Math.min(64, loops);
}

/** Short badge text for a step: "50%", "×3", "1:4", joined. */
export function stepLogicLabel(note: Note): string {
  const parts: string[] = [];
  const chance = noteChance(note);
  if (chance < 1) parts.push(`${Math.round(chance * 100)}%`);
  const ratchet = noteRatchet(note);
  if (ratchet > 1) parts.push(`×${ratchet}`);
  const cond = noteCondition(note);
  if (cond) parts.push(`${cond.n}:${cond.of}`);
  return parts.join(' ');
}
