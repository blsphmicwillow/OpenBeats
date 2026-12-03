import { beforeEach, describe, expect, it } from 'vitest';
import { blankProject, note } from './model/defaults';
import { currentPattern, useApp } from './store';
import { quantize } from './model/noteTools';

describe('setChannelNotes', () => {
  beforeEach(() => {
    const project = blankProject();
    const pattern = currentPattern(project)!;
    pattern.notes[project.channels[0].id] = [{ ...note(60, 1.4), id: 'a' }];
    useApp.setState({ project, history: { past: [], future: [] } });
  });

  it('applies a transform to the current pattern as one undo step', () => {
    const channel = useApp.getState().project.channels[0].id;
    useApp.getState().applyNoteTool(channel, (notes) => quantize(notes, new Set(['a']), 1));
    expect(currentPattern(useApp.getState().project)!.notes[channel][0].start).toBe(1);
    expect(useApp.getState().history.past).toHaveLength(1);
    useApp.getState().undo();
    expect(currentPattern(useApp.getState().project)!.notes[channel][0].start).toBe(1.4);
  });

  it('coalesces repeated drags into one undo step', () => {
    const channel = useApp.getState().project.channels[0].id;
    for (const start of [2, 3, 4]) {
      useApp.getState().applyNoteTool(channel, (notes) => notes.map((x) => ({ ...x, start })), 'drag-1');
    }
    expect(useApp.getState().history.past).toHaveLength(1);
  });
});
