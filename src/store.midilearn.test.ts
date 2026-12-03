import { beforeEach, describe, expect, it } from 'vitest';
import { blankProject } from './model/defaults';
import { handleMidiEvent, normalizeProject, useApp } from './store';

describe('MIDI learn store', () => {
  beforeEach(() => {
    const project = blankProject();
    useApp.setState((s) => ({ project, history: { past: [], future: [] }, ui: { ...s.ui, midiLearn: null } }));
  });

  it('links the next controller move to the waiting control, then drives it', () => {
    const strip = useApp.getState().project.strips[1].id;
    useApp.getState().learnMidi({ kind: 'strip', id: strip, param: 'gain' });
    handleMidiEvent({ type: 'cc', controller: 7, value: 0.5, channel: 2 });
    expect(useApp.getState().ui.midiLearn).toBeNull();
    expect(useApp.getState().project.midiLinks).toEqual([
      { controller: 7, midiChannel: 2, target: { kind: 'strip', id: strip, param: 'gain' } },
    ]);

    handleMidiEvent({ type: 'cc', controller: 7, value: 1, channel: 2 });
    expect(useApp.getState().project.strips.find((s) => s.id === strip)!.gain).toBe(1.3);
    // Another channel's CC 7 does nothing.
    handleMidiEvent({ type: 'cc', controller: 7, value: 0, channel: 0 });
    expect(useApp.getState().project.strips.find((s) => s.id === strip)!.gain).toBe(1.3);

    // A sweep of moves is one undo step.
    const before = useApp.getState().history.past.length;
    handleMidiEvent({ type: 'cc', controller: 7, value: 0.2, channel: 2 });
    handleMidiEvent({ type: 'cc', controller: 7, value: 0.3, channel: 2 });
    expect(useApp.getState().history.past.length).toBeLessThanOrEqual(before + 1);
  });

  it('drives channel controls and survives a save round trip', () => {
    const channel = useApp.getState().project.channels[0].id;
    useApp.getState().learnMidi({ kind: 'channel', id: channel, param: 'pan' });
    handleMidiEvent({ type: 'cc', controller: 10, value: 0, channel: 0 });
    handleMidiEvent({ type: 'cc', controller: 10, value: 64 / 127, channel: 0 });
    expect(useApp.getState().project.channels[0].pan).toBe(0);
    const reloaded = normalizeProject(JSON.parse(JSON.stringify(useApp.getState().project)));
    expect(reloaded.midiLinks).toHaveLength(1);
    useApp.getState().unlinkMidi({ kind: 'channel', id: channel, param: 'pan' });
    expect(useApp.getState().project.midiLinks).toEqual([]);
  });
});
