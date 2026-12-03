import { describe, expect, it } from 'vitest';
import { eventsAtPatternStep, eventsAtSongStep, patternSteps } from '../audio/sequencer';
import { buildPlaybackSnapshot } from '../lib/nativeAudio';
import { blankProject } from './defaults';
import {
  hash01,
  notePlays,
  patternHasStepLogic,
  resolveNotes,
  stepLogicLabel,
  unrollLoops,
} from './stepLogic';
import type { Note, Project } from './types';

const n = (id: string, start: number, extra: Partial<Note> = {}): Note => ({ id, pitch: 60, start, len: 1, vel: 0.8, ...extra });

describe('step logic', () => {
  it('hash01 is stable and spread out', () => {
    expect(hash01('a')).toBe(hash01('a'));
    expect(hash01('a')).not.toBe(hash01('b'));
    const values = Array.from({ length: 2000 }, (_, i) => hash01(`0||x|${i}`));
    const mean = values.reduce((a, b) => a + b, 0) / values.length;
    expect(mean).toBeGreaterThan(0.45);
    expect(mean).toBeLessThan(0.55);
    expect(values.every((v) => v >= 0 && v < 1)).toBe(true);
  });

  it('chance plays about that share of loops, the same every time', () => {
    const note = n('x', 0, { chance: 0.25 });
    const plays = Array.from({ length: 4000 }, (_, i) => notePlays(note, i, 7));
    const share = plays.filter(Boolean).length / plays.length;
    expect(share).toBeGreaterThan(0.21);
    expect(share).toBeLessThan(0.29);
    expect(Array.from({ length: 4000 }, (_, i) => notePlays(note, i, 7))).toEqual(plays);
    // Another seed re-rolls.
    expect(Array.from({ length: 64 }, (_, i) => notePlays(note, i, 8))).not.toEqual(plays.slice(0, 64));
    expect(notePlays(n('y', 0, { chance: 0 }), 3, 0)).toBe(false);
  });

  it('conditions play on loop n of every m', () => {
    const note = n('x', 0, { cond: { n: 2, of: 4 } });
    expect([0, 1, 2, 3, 4, 5, 6, 7].map((i) => notePlays(note, i, 0))).toEqual([false, true, false, false, false, true, false, false]);
    // Bad conditions are ignored.
    expect(notePlays(n('y', 0, { cond: { n: 1, of: 1 } }), 3, 0)).toBe(true);
  });

  it('ratchets split a note into equal retriggers', () => {
    const out = resolveNotes([n('x', 4, { ratchet: 4, len: 2 })], 0, 0);
    expect(out.map((x) => [x.start, x.len])).toEqual([
      [4, 0.5],
      [4.5, 0.5],
      [5, 0.5],
      [5.5, 0.5],
    ]);
    const plain = [n('a', 0)];
    expect(resolveNotes(plain, 3, 0)).toBe(plain);
  });

  it('labels and unroll counts', () => {
    expect(stepLogicLabel(n('x', 0, { chance: 0.5, ratchet: 3, cond: { n: 1, of: 4 } }))).toBe('50% ×3 1:4');
    expect(stepLogicLabel(n('x', 0))).toBe('');
    const project = blankProject();
    const pattern = project.patterns[0];
    expect(unrollLoops(pattern)).toBe(1);
    pattern.notes[project.channels[0].id] = [n('a', 0, { cond: { n: 1, of: 3 } }), n('b', 2, { cond: { n: 1, of: 4 } })];
    expect(unrollLoops(pattern)).toBe(12);
    expect(patternHasStepLogic(pattern)).toBe(true);
  });

  it('off-grid notes and ratchets reach the Web Audio sequencer with an offset', () => {
    const project = blankProject();
    const ch = project.channels[0].id;
    project.patterns[0].notes = { [ch]: [n('a', 2, { ratchet: 2 }), n('b', 5.25)] };
    const at = (step: number) => eventsAtPatternStep(project, project.patterns[0].id, step).map((e) => e.offset ?? 0);
    expect(at(2)).toEqual([0, 0.5]);
    expect(at(5)).toEqual([0.25]);
    expect(at(6)).toEqual([]);
  });
});

/** Every note the song plays, as "start@channel:pitch", from a list of events. */
function liveSong(project: Project): string[] {
  const out: string[] = [];
  for (let step = 0; step < 64; step++) {
    for (const e of eventsAtSongStep(project, step)) out.push(`${(step + (e.offset ?? 0)).toFixed(3)}@${e.channelId}:${e.pitch}`);
  }
  return out.sort();
}

/** The same, expanded from the native snapshot's clips and patterns. */
function nativeSong(project: Project): string[] {
  const snap = buildPlaybackSnapshot(project, true, 0);
  const out: string[] = [];
  for (const clip of snap.clips) {
    const pattern = snap.patterns.find((p) => p.id === clip.pattern)!;
    const len = pattern.bars * 16;
    for (let cycle = 0; cycle * len < clip.len; cycle++) {
      for (const note of pattern.notes) {
        const at = cycle * len + note.start;
        if (at < clip.len) out.push(`${(clip.start + at).toFixed(3)}@${note.channel}:${note.pitch}`);
      }
    }
  }
  return out.sort();
}

describe('native parity', () => {
  it('the native snapshot plays the same chance, condition and ratchet notes as Web Audio', () => {
    const project = blankProject();
    const ch = project.channels[0].id;
    const pattern = project.patterns[0];
    pattern.bars = 1;
    pattern.notes = {
      [ch]: [
        n('k', 0),
        n('c', 4, { chance: 0.5 }),
        n('d', 8, { cond: { n: 2, of: 2 } }),
        n('r', 12, { ratchet: 3, len: 1.5 }),
      ],
    };
    project.seed = 3;
    project.clips = [
      { id: 'c1', pattern: pattern.id, track: 0, start: 0, len: 32 },
      { id: 'c2', pattern: pattern.id, track: 1, start: 32, len: 32 },
    ];
    expect(patternSteps(project, pattern.id)).toBe(16);
    const live = liveSong(project);
    expect(nativeSong(project)).toEqual(live);
    // Two loops per clip × two clips: the plain kick plays 4 times, the
    // condition twice (loop 2 of each clip), ratchets 3 × 4.
    expect(live.filter((x) => x.startsWith('0.000') || /^(16|32|48)\.000/.test(x)).length).toBe(4);
    expect(live.filter((x) => /^(8|24|40|56)\.000/.test(x))).toHaveLength(2);
    expect(live.filter((x) => /^(12|28|44|60)\.(000|500)|^(13|29|45|61)\.000/.test(x))).toHaveLength(12);
  });

  it('pattern mode unrolls enough loops and keeps sub-step starts', () => {
    const project = blankProject();
    const ch = project.channels[0].id;
    const pattern = project.patterns[0];
    pattern.bars = 1;
    pattern.notes = { [ch]: [n('d', 0, { cond: { n: 1, of: 4 } }), n('r', 2, { ratchet: 2 })] };
    project.currentPattern = pattern.id;
    const snap = buildPlaybackSnapshot(project, false, 0);
    expect(snap.steps).toBe(64);
    const starts = snap.notes.map((x) => x.start);
    expect(starts.filter((s) => s % 16 === 0)).toEqual([0]);
    expect(starts.filter((s) => s === 2 || s === 2.5 || s === 50 || s === 50.5)).toHaveLength(4);
  });
});
