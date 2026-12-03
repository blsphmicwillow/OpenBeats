import { beforeEach, describe, expect, it } from 'vitest';
import { blankProject } from './model/defaults';
import { useApp } from './store';

describe('session capture', () => {
  beforeEach(() => {
    const project = blankProject();
    useApp.setState((s) => ({
      project,
      sessionCapture: { armed: false, spans: [] },
      transport: { ...s.transport, playing: false, sessionMode: false },
    }));
  });

  it('arming and disarming with nothing played adds no clips', () => {
    const before = useApp.getState().project.clips.length;
    useApp.getState().toggleSessionCapture();
    expect(useApp.getState().sessionCapture.armed).toBe(true);
    useApp.getState().toggleSessionCapture();
    expect(useApp.getState().sessionCapture.armed).toBe(false);
    expect(useApp.getState().project.clips.length).toBe(before);
  });

  it('commits captured spans after the last clip, on a bar, as one undo step', () => {
    const state = useApp.getState();
    const pattern = state.project.patterns[0].id;
    state.patchProject((p) => {
      p.clips = [{ id: 'x', pattern, track: 0, start: 0, len: 20 }];
    });
    useApp.setState({
      sessionCapture: {
        armed: true,
        spans: [
          { track: 0, pattern, start: 18, end: 34 },
          { track: 1, pattern, start: 34 },
        ],
      },
    });
    // Not playing: open spans close at the latest known step (34), so the
    // still-open one is empty and dropped.
    useApp.getState().toggleSessionCapture();
    const clips = useApp.getState().project.clips;
    expect(clips).toHaveLength(2);
    expect(clips[1]).toMatchObject({ pattern, track: 0, start: 32 + 2, len: 16 });
    useApp.getState().undo();
    expect(useApp.getState().project.clips).toHaveLength(1);
  });
});
