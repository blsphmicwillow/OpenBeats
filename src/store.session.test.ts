import { beforeEach, describe, expect, it } from 'vitest';
import { blankProject } from './model/defaults';
import { emptyLive } from './model/session';
import { sessionGrid, useApp } from './store';

describe('Session view store', () => {
  beforeEach(() => {
    const project = blankProject();
    useApp.setState((s) => ({
      project,
      history: { past: [], future: [] },
      session: emptyLive(project.tracks.length),
      transport: { ...s.transport, playing: false, sessionMode: false },
    }));
  });

  it('assigns slots as undoable edits saved with the project', () => {
    const pattern = useApp.getState().project.patterns[0].id;
    useApp.getState().assignSessionSlot(1, 2, pattern);
    expect(sessionGrid(useApp.getState().project).slots[1][2]).toBe(pattern);
    expect(useApp.getState().history.past).toHaveLength(1);
    useApp.getState().undo();
    expect(sessionGrid(useApp.getState().project).slots[1][2]).toBeNull();
  });

  it('starts session playback at once when stopped, and queues while it runs', () => {
    const [a, b] = useApp.getState().project.patterns.map((p) => p.id);
    useApp.getState().assignSessionSlot(0, 0, a);
    useApp.getState().assignSessionSlot(0, 1, b);
    useApp.getState().launchSessionSlot(0, 0);
    let state = useApp.getState();
    expect(state.transport.sessionMode).toBe(true);
    expect(state.session.active[0]).toEqual({ pattern: a, start: 0, scene: 0 });

    // Pretend the transport is rolling: the next launch waits for the boundary.
    useApp.setState((s) => ({ transport: { ...s.transport, playing: true } }));
    useApp.getState().launchSessionSlot(0, 1);
    state = useApp.getState();
    expect(state.session.active[0]?.pattern).toBe(a);
    expect(state.session.queued[0]).toBe(b);

    useApp.getState().stopSession();
    expect(useApp.getState().session.queued.every((q) => q === null)).toBe(true);
    useApp.getState().stop();
    expect(useApp.getState().transport.sessionMode).toBe(false);
    expect(useApp.getState().session.active.every((x) => x === null)).toBe(true);
  });

  it('loads old projects without a session as an empty grid', () => {
    const grid = sessionGrid(blankProject());
    expect(grid.slots.flat().every((slot) => slot === null)).toBe(true);
  });
});
