/**
 * Piano roll note transformations. Each tool takes the channel's notes and the
 * selected ids and returns a new array; input notes are never mutated. Tools
 * that create notes give them fresh ids.
 */
import { uid } from './defaults';
import type { Note } from './types';

export type NoteShape = Omit<Note, 'id'>;
export type ArpMode = 'up' | 'down' | 'updown';

const MIN_LEN = 0.25;
const clampPitch = (p: number) => Math.max(0, Math.min(127, p));
const clampVel = (v: number) => Math.max(0.05, Math.min(1, v));

function mapSelected(notes: Note[], ids: Set<string>, fn: (note: Note) => Partial<Note>): Note[] {
  return notes.map((note) => (ids.has(note.id) ? { ...note, ...fn(note) } : { ...note }));
}

function split(notes: Note[], ids: Set<string>) {
  return {
    picked: notes.filter((x) => ids.has(x.id)),
    rest: notes.filter((x) => !ids.has(x.id)).map((x) => ({ ...x })),
  };
}

function span(notes: Note[]) {
  const from = Math.min(...notes.map((x) => x.start));
  const to = Math.max(...notes.map((x) => x.start + x.len));
  return { from, to };
}

/** Notes grouped by identical start time, in time order. */
function chords(notes: Note[]): Note[][] {
  const groups = new Map<number, Note[]>();
  for (const note of notes) {
    const key = Math.round(note.start * 1000);
    groups.set(key, [...(groups.get(key) ?? []), note]);
  }
  return [...groups.entries()].sort((a, b) => a[0] - b[0]).map(([, group]) => group.sort((a, b) => a.pitch - b.pitch));
}

export function quantize(notes: Note[], ids: Set<string>, grid: number, strength = 1): Note[] {
  const g = grid > 0 ? grid : 1;
  return mapSelected(notes, ids, (x) => ({ start: Math.max(0, x.start + (Math.round(x.start / g) * g - x.start) * strength) }));
}

export function humanize(
  notes: Note[],
  ids: Set<string>,
  amount: { timing: number; velocity: number },
  rng: () => number = Math.random,
): Note[] {
  return mapSelected(notes, ids, (x) => ({
    start: Math.max(0, x.start + (rng() * 2 - 1) * amount.timing),
    vel: clampVel(x.vel + (rng() * 2 - 1) * amount.velocity),
  }));
}

/** Each selected note lasts until the next later start among the selection. */
export function legato(notes: Note[], ids: Set<string>): Note[] {
  const starts = [...new Set(notes.filter((x) => ids.has(x.id)).map((x) => x.start))].sort((a, b) => a - b);
  return mapSelected(notes, ids, (x) => {
    const next = starts.find((s) => s > x.start);
    return next === undefined ? {} : { len: next - x.start };
  });
}

export function chopNotes(notes: Note[], ids: Set<string>, size: number): Note[] {
  const piece = Math.max(MIN_LEN, size);
  const { picked, rest } = split(notes, ids);
  const out = [...rest];
  for (const note of picked) {
    for (let at = 0; at < note.len - 1e-6; at += piece) {
      out.push({ ...note, id: uid('n'), start: note.start + at, len: Math.min(piece, note.len - at) });
    }
  }
  return out;
}

/** Merges touching or overlapping notes of the same pitch. */
export function glueNotes(notes: Note[], ids: Set<string>): Note[] {
  const { picked, rest } = split(notes, ids);
  const byPitch = new Map<number, Note[]>();
  for (const note of picked) byPitch.set(note.pitch, [...(byPitch.get(note.pitch) ?? []), note]);
  const out = [...rest];
  for (const group of byPitch.values()) {
    group.sort((a, b) => a.start - b.start);
    let current = { ...group[0] };
    for (const note of group.slice(1)) {
      const end = current.start + current.len;
      if (note.start <= end + 1e-6) {
        current.len = Math.max(end, note.start + note.len) - current.start;
      } else {
        out.push(current);
        current = { ...note };
      }
    }
    out.push(current);
  }
  return out;
}

/** Offsets each chord's notes low to high, keeping every note's end. */
export function strum(notes: Note[], ids: Set<string>, spread: number): Note[] {
  const offsets = new Map<string, number>();
  for (const chord of chords(notes.filter((x) => ids.has(x.id)))) {
    chord.forEach((note, i) => offsets.set(note.id, i * spread));
  }
  return mapSelected(notes, ids, (x) => {
    const shift = Math.min(offsets.get(x.id) ?? 0, Math.max(0, x.len - MIN_LEN));
    return { start: x.start + shift, len: x.len - shift };
  });
}

/** Turns each selected chord (2+ notes sharing a start) into a sequence at `rate` steps. */
export function arpeggiate(notes: Note[], ids: Set<string>, mode: ArpMode, rate: number): Note[] {
  const step = Math.max(MIN_LEN, rate);
  const { picked, rest } = split(notes, ids);
  const out = [...rest];
  for (const chord of chords(picked)) {
    if (chord.length < 2) {
      out.push(...chord.map((x) => ({ ...x })));
      continue;
    }
    const up = chord;
    const order =
      mode === 'up' ? up : mode === 'down' ? [...up].reverse() : [...up, ...[...up].reverse().slice(1, -1)];
    const length = Math.max(...chord.map((x) => x.len));
    const count = Math.max(1, Math.floor(length / step + 1e-6));
    for (let i = 0; i < count; i += 1) {
      const source = order[i % order.length];
      out.push({ ...source, id: uid('n'), start: chord[0].start + i * step, len: step });
    }
  }
  return out;
}

export function flipTime(notes: Note[], ids: Set<string>): Note[] {
  const picked = notes.filter((x) => ids.has(x.id));
  if (!picked.length) return notes.map((x) => ({ ...x }));
  const { from, to } = span(picked);
  return mapSelected(notes, ids, (x) => ({ start: from + (to - (x.start + x.len)) }));
}

export function flipPitch(notes: Note[], ids: Set<string>): Note[] {
  const pitches = notes.filter((x) => ids.has(x.id)).map((x) => x.pitch);
  if (!pitches.length) return notes.map((x) => ({ ...x }));
  const sum = Math.min(...pitches) + Math.max(...pitches);
  return mapSelected(notes, ids, (x) => ({ pitch: clampPitch(sum - x.pitch) }));
}

export function velocityRamp(notes: Note[], ids: Set<string>, from: number, to: number): Note[] {
  const ordered = notes.filter((x) => ids.has(x.id)).sort((a, b) => a.start - b.start || a.pitch - b.pitch);
  const index = new Map(ordered.map((x, i) => [x.id, i]));
  const last = Math.max(1, ordered.length - 1);
  return mapSelected(notes, ids, (x) => ({ vel: clampVel(from + ((to - from) * (index.get(x.id) ?? 0)) / last) }));
}

/** Moves out-of-key notes to the nearest scale note (downwards on a tie). */
export function snapToScale(notes: Note[], ids: Set<string>, root: number, intervals: number[]): Note[] {
  if (!intervals.length) return notes.map((x) => ({ ...x }));
  const inKey = (p: number) => intervals.includes((((p - root) % 12) + 12) % 12);
  return mapSelected(notes, ids, (x) => {
    if (inKey(x.pitch)) return {};
    for (let d = 1; d <= 6; d += 1) {
      if (x.pitch - d >= 0 && inKey(x.pitch - d)) return { pitch: x.pitch - d };
      if (x.pitch + d <= 127 && inKey(x.pitch + d)) return { pitch: x.pitch + d };
    }
    return {};
  });
}

export function transposeNotes(notes: Note[], ids: Set<string>, semitones: number): Note[] {
  return mapSelected(notes, ids, (x) => ({ pitch: clampPitch(x.pitch + semitones) }));
}

export function nudgeNotes(notes: Note[], ids: Set<string>, steps: number): Note[] {
  return mapSelected(notes, ids, (x) => ({ start: Math.max(0, x.start + steps) }));
}

export function notesInBox(
  notes: Note[],
  box: { fromStep: number; toStep: number; lowPitch: number; highPitch: number },
): Set<string> {
  const from = Math.min(box.fromStep, box.toStep);
  const to = Math.max(box.fromStep, box.toStep);
  const low = Math.min(box.lowPitch, box.highPitch);
  const high = Math.max(box.lowPitch, box.highPitch);
  return new Set(
    notes.filter((x) => x.start < to && x.start + x.len > from && x.pitch >= low && x.pitch <= high).map((x) => x.id),
  );
}

/** Clipboard form: id-free, relative to the earliest start. */
export function copyNotes(notes: Note[], ids: Set<string>): NoteShape[] {
  const picked = notes.filter((x) => ids.has(x.id)).sort((a, b) => a.start - b.start || a.pitch - b.pitch);
  if (!picked.length) return [];
  const from = picked[0].start;
  return picked.map(({ pitch, start, len, vel }) => ({ pitch, start: start - from, len, vel }));
}

export function pasteNotes(notes: Note[], clip: NoteShape[], at: number): { notes: Note[]; ids: Set<string> } {
  const added = clip.map((x) => ({ ...x, id: uid('n'), start: Math.max(0, at) + x.start }));
  return { notes: [...notes.map((x) => ({ ...x })), ...added], ids: new Set(added.map((x) => x.id)) };
}

export function duplicateNotes(notes: Note[], ids: Set<string>): { notes: Note[]; ids: Set<string> } {
  const picked = notes.filter((x) => ids.has(x.id));
  if (!picked.length) return { notes: notes.map((x) => ({ ...x })), ids: new Set() };
  const { to } = span(picked);
  return pasteNotes(notes, copyNotes(notes, ids), to);
}
