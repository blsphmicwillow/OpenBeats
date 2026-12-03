import { beforeEach, describe, expect, it } from 'vitest';
import { blankProject } from './model/defaults';
import { channelNotes, finishMidiTake, handleMidiEvent, useApp } from './store';

function arm(record: boolean, playing: boolean) {
  useApp.setState((s) => ({ transport: { ...s.transport, record, playing, songMode: false } }));
}

describe('MIDI recording', () => {
  beforeEach(() => {
    const project = blankProject();
    project.selectedChannel = project.channels[3].id;
    useApp.setState((s) => ({
      project,
      history: { past: [], future: [] },
      settings: { ...s.settings, snap: 1, midi: { enabled: true, device: '', snapRecording: true } },
    }));
  });

  it('writes played notes to the selected channel as one undo step per take', () => {
    arm(true, true);
    handleMidiEvent({ type: 'on', pitch: 60, velocity: 0.5 }, 0.1);
    handleMidiEvent({ type: 'on', pitch: 64, velocity: 1 }, 4.2);
    handleMidiEvent({ type: 'off', pitch: 60 }, 2.2);
    handleMidiEvent({ type: 'off', pitch: 64 }, 9);
    finishMidiTake();
    const state = useApp.getState();
    const notes = channelNotes(state.project, state.project.selectedChannel!)
      .map(({ pitch, start, len, vel }) => ({ pitch, start, len, vel }))
      .sort((a, b) => a.start - b.start);
    expect(notes).toEqual([
      { pitch: 60, start: 0, len: 2, vel: 0.5 },
      { pitch: 64, start: 4, len: 5, vel: 1 },
    ]);
    expect(state.history.past).toHaveLength(1);
  });

  it('wraps the position into the pattern', () => {
    arm(true, true);
    handleMidiEvent({ type: 'on', pitch: 62, velocity: 1 }, 33);
    handleMidiEvent({ type: 'off', pitch: 62 }, 34);
    finishMidiTake();
    const state = useApp.getState();
    expect(channelNotes(state.project, state.project.selectedChannel!)[0].start).toBe(1);
  });

  it('only auditions when not recording', () => {
    arm(false, true);
    handleMidiEvent({ type: 'on', pitch: 60, velocity: 1 }, 0);
    handleMidiEvent({ type: 'off', pitch: 60 }, 1);
    arm(true, false);
    handleMidiEvent({ type: 'on', pitch: 60, velocity: 1 }, 0);
    handleMidiEvent({ type: 'off', pitch: 60 }, 1);
    const state = useApp.getState();
    expect(channelNotes(state.project, state.project.selectedChannel!)).toEqual([]);
    expect(state.history.past).toHaveLength(0);
  });
});
