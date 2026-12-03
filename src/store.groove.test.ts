import { beforeEach, describe, expect, it } from 'vitest';
import { blankProject } from './model/defaults';
import { PRESET_GROOVES } from './model/groove';
import { currentPattern, normalizeProject, useApp } from './store';

describe('groove store', () => {
  beforeEach(() => {
    useApp.setState({ project: blankProject(), history: { past: [], future: [] } });
  });

  it('saves grooves with the project and reloads them', () => {
    const g = { id: 'g1', name: 'Mine', slots: PRESET_GROOVES[0].slots };
    useApp.getState().saveGroove(g);
    const saved = JSON.parse(JSON.stringify(useApp.getState().project));
    expect(normalizeProject(saved).grooves).toEqual([g]);
    useApp.getState().removeGroove('g1');
    expect(useApp.getState().project.grooves).toBeUndefined();
  });

  it('applies a groove to every channel of the current pattern as one undo', () => {
    const heavy = PRESET_GROOVES[1];
    const ch = useApp.getState().project.selectedChannel;
    useApp.getState().applyNoteTool(ch, () => [0, 1, 2, 3].map((s) => ({ id: `n${s}`, pitch: 60, start: s, len: 1, vel: 0.8 })));
    useApp.setState({ history: { past: [], future: [] } });
    const before = JSON.stringify(currentPattern(useApp.getState().project)!.notes);
    useApp.getState().applyGrooveToPattern(heavy, 1);
    const notes = Object.values(currentPattern(useApp.getState().project)!.notes).flat();
    const odd = notes.filter((n) => Math.round(n.start) % 2 === 1);
    expect(odd.length).toBeGreaterThan(0);
    expect(odd.every((n) => n.start % 1 !== 0)).toBe(true);
    expect(useApp.getState().history.past).toHaveLength(1);
    useApp.getState().undo();
    expect(JSON.stringify(currentPattern(useApp.getState().project)!.notes)).toBe(before);
  });
});
