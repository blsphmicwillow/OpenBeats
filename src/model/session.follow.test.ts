import { describe, expect, it } from 'vitest';
import {
  advanceSession,
  applyFollowActions,
  captureChanges,
  captureToClips,
  closeCapture,
  emptyLive,
  followTarget,
  normalizeSession,
  queueScene,
  queueSlot,
  queueStopAll,
  setFollow,
  setSlot,
  type SessionGrid,
} from './session';

function grid(): SessionGrid {
  // One track with slots in scenes 0, 1 and 3 (scene 2 empty).
  let g = normalizeSession({ scenes: 4 }, 2);
  g = setSlot(g, 0, 0, 'a');
  g = setSlot(g, 0, 1, 'b');
  g = setSlot(g, 0, 3, 'd');
  return g;
}

describe('follow actions', () => {
  it('normalizes stored follow actions and drops bad ones', () => {
    const g = normalizeSession({ scenes: 2, follow: [[{ action: 'next', bars: 200 }, { action: 'jump', bars: 1 }]] }, 2);
    expect(g.follow).toEqual([
      [{ action: 'next', bars: 64 }, null],
      [null, null],
    ]);
    expect(normalizeSession(undefined, 1).follow).toEqual([[null, null, null, null]]);
  });

  it('clearing a slot clears its follow action', () => {
    let g = setFollow(grid(), 0, 1, { action: 'stop', bars: 2 });
    expect(g.follow[0][1]).toEqual({ action: 'stop', bars: 2 });
    g = setSlot(g, 0, 1, null);
    expect(g.follow[0][1]).toBeNull();
  });

  it('picks targets among filled slots, wrapping around', () => {
    const g = grid();
    expect(followTarget(g, 0, 1, 'next')).toBe(3);
    expect(followTarget(g, 0, 3, 'next')).toBe(0);
    expect(followTarget(g, 0, 0, 'previous')).toBe(3);
    expect(followTarget(g, 0, 3, 'previous')).toBe(1);
    expect(followTarget(g, 0, 3, 'first')).toBe(0);
    expect(followTarget(g, 0, 1, 'again')).toBe(1);
    expect(followTarget(g, 0, 1, 'stop')).toBeNull();
    expect(followTarget(g, 0, 0, 'random', () => 0.99)).toBe(3);
    expect(followTarget(g, 0, 0, 'other', () => 0)).toBe(1);
    expect(followTarget(g, 0, 0, 'other', () => 0.99)).toBe(3);
    expect(followTarget(g, 1, 0, 'next')).toBeNull();
  });

  it('fires exactly N bars after the slot started', () => {
    const g = setFollow(grid(), 0, 0, { action: 'next', bars: 2 });
    const live = advanceSession(queueSlot(emptyLive(2), 0, 'a', 0), 0, 1);
    expect(live.active[0]).toEqual({ pattern: 'a', start: 0, scene: 0 });
    expect(applyFollowActions(live, g, 31, 16)).toBe(live);
    const moved = applyFollowActions(live, g, 32, 16);
    expect(moved.active[0]).toEqual({ pattern: 'b', start: 32, scene: 1 });
  });

  it('a stop follow action stops the track; a queued launch wins', () => {
    const g = setFollow(grid(), 0, 0, { action: 'stop', bars: 1 });
    const live = advanceSession(queueSlot(emptyLive(2), 0, 'a', 0), 0, 1);
    expect(applyFollowActions(live, g, 16, 16).active[0]).toBeNull();
    const queued = queueSlot(live, 0, 'd', 3);
    expect(applyFollowActions(queued, g, 16, 16)).toBe(queued);
  });

  it('scene launches remember their scene', () => {
    const g = grid();
    const live = advanceSession(queueScene(emptyLive(2), g, 1), 0, 1);
    expect(live.active[0]).toEqual({ pattern: 'b', start: 0, scene: 1 });
    expect(live.active[1]).toBeNull();
  });
});

describe('performance capture', () => {
  it('records spans as slots change and lays them out from a bar', () => {
    const g = grid();
    const empty = emptyLive(2);
    const a = advanceSession(queueSlot(empty, 0, 'a', 0), 4, 1);
    let spans = captureChanges([], empty, a, 4);
    const b = advanceSession(queueSlot(a, 0, 'b', 1), 20, 1);
    spans = captureChanges(spans, a, b, 20);
    // No change: nothing recorded.
    expect(captureChanges(spans, b, b, 21)).toBe(spans);
    const stopped = advanceSession(queueStopAll(b), 36, 1);
    spans = captureChanges(spans, b, stopped, 36);
    expect(spans).toEqual([
      { track: 0, pattern: 'a', start: 4, end: 20 },
      { track: 0, pattern: 'b', start: 20, end: 36 },
    ]);
    // The first captured bar (step 0) lands on step 64.
    expect(captureToClips(spans, 64, 16)).toEqual([
      { track: 0, pattern: 'a', start: 68, len: 16 },
      { track: 0, pattern: 'b', start: 84, len: 16 },
    ]);
    expect(g.slots[0][0]).toBe('a');
  });

  it('closes open spans when the performance stops and drops empty ones', () => {
    const spans = closeCapture(
      [
        { track: 0, pattern: 'a', start: 0 },
        { track: 1, pattern: 'b', start: 8, end: 8 },
      ],
      12,
    );
    expect(spans).toEqual([{ track: 0, pattern: 'a', start: 0, end: 12 }]);
    expect(captureToClips([], 0, 16)).toEqual([]);
  });

  it('follow-action moves are captured like manual launches', () => {
    const g = setFollow(grid(), 0, 0, { action: 'next', bars: 1 });
    const empty = emptyLive(2);
    const live = advanceSession(queueSlot(empty, 0, 'a', 0), 0, 1);
    let spans = captureChanges([], empty, live, 0);
    const moved = advanceSession(applyFollowActions(live, g, 16, 16), 16, 16);
    spans = captureChanges(spans, live, moved, 16);
    expect(closeCapture(spans, 32)).toEqual([
      { track: 0, pattern: 'a', start: 0, end: 16 },
      { track: 0, pattern: 'b', start: 16, end: 32 },
    ]);
  });
});
