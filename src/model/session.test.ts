import { describe, expect, it } from 'vitest';
import { blankProject } from './defaults';
import {
  advanceSession,
  emptyLive,
  eventsAtSessionStep,
  normalizeSession,
  queueScene,
  queueSlot,
  queueStop,
  setSlot,
} from './session';

describe('session model', () => {
  it('normalizes missing and ragged data to a grid of tracks × scenes', () => {
    const project = blankProject();
    const session = normalizeSession(undefined, project.tracks.length);
    expect(session.scenes).toBe(4);
    expect(session.quantize).toBe(16);
    expect(normalizeSession({ quantize: 4 }, 1).quantize).toBe(4);
    expect(normalizeSession({ quantize: 3 }, 1).quantize).toBe(16);
    expect(session.slots).toHaveLength(project.tracks.length);
    expect(session.slots.every((col) => col.length === 4 && col.every((s) => s === null))).toBe(true);
    const fixed = normalizeSession({ scenes: 2, slots: [['p1'], 'bad', [null, 'p2', 'extra']] }, 3);
    expect(fixed.slots).toEqual([
      ['p1', null],
      [null, null],
      [null, 'p2'],
    ]);
  });

  it('sets a slot, growing scenes when needed', () => {
    const session = setSlot(normalizeSession(undefined, 2), 1, 5, 'p');
    expect(session.scenes).toBe(6);
    expect(session.slots[1][5]).toBe('p');
    expect(session.slots[0]).toHaveLength(6);
  });

  it('starts queued launches on the next quantize boundary, one slot per track', () => {
    let live = queueSlot(emptyLive(2), 0, 'a');
    live = queueSlot(live, 1, 'b');
    // Step 3 is not a bar line at 16-step quantize.
    expect(advanceSession(live, 3, 16).active).toEqual([null, null]);
    live = advanceSession(live, 16, 16);
    expect(live.active).toEqual([
      { pattern: 'a', start: 16 },
      { pattern: 'b', start: 16 },
    ]);
    expect(live.queued).toEqual([undefined, undefined]);
    // Relaunching a track replaces its clip at the next boundary.
    live = advanceSession(queueSlot(live, 0, 'c'), 32, 16);
    expect(live.active[0]).toEqual({ pattern: 'c', start: 32 });
    expect(live.active[1]).toEqual({ pattern: 'b', start: 16 });
  });

  it('stops a track or launches a whole scene', () => {
    let live = advanceSession(queueSlot(emptyLive(2), 1, 'b'), 0, 4);
    live = advanceSession(queueStop(live, 1), 4, 4);
    expect(live.active[1]).toBeNull();
    const session = { scenes: 2, slots: [['a', 'x'], [null, 'y']], quantize: 4 };
    live = advanceSession(queueScene(live, session, 1), 8, 4);
    expect(live.active.map((a) => a?.pattern ?? null)).toEqual(['x', 'y']);
    // A scene with an empty slot stops that track.
    live = advanceSession(queueScene(live, session, 0), 12, 4);
    expect(live.active.map((a) => a?.pattern ?? null)).toEqual(['a', null]);
  });

  it('plays each active pattern looped from its own start', () => {
    const project = blankProject();
    const pattern = project.patterns[0];
    const kick = project.channels[0].id;
    pattern.bars = 1;
    pattern.notes[kick] = [{ id: 'n', pitch: 36, start: 2, len: 1, vel: 1 }];
    const live = { active: [{ pattern: pattern.id, start: 5 }, null], queued: [undefined, undefined] };
    const hit = (step: number) => eventsAtSessionStep(project, live, step).filter((e) => e.channelId === kick).length;
    expect(hit(7)).toBe(1);
    expect(hit(7 + 16)).toBe(1);
    expect(hit(8)).toBe(0);
    expect(hit(4)).toBe(0);
  });
});
