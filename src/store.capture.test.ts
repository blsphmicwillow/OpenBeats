import { beforeEach, describe, expect, it, vi } from 'vitest';
import { blankProject } from './model/defaults';
import { captureKeyNote, currentPattern, handleMidiEvent, useApp } from './store';

describe('retrospective MIDI capture', () => {
  beforeEach(() => {
    const project = blankProject();
    project.bpm = 120;
    useApp.setState((s) => ({
      project,
      captureCount: 0,
      transport: { ...s.transport, playing: false, record: false },
      settings: { ...s.settings, midi: { ...s.settings.midi, snapRecording: false } },
    }));
  });

  it('remembers notes played while stopped and writes the last phrase on Capture', () => {
    const now = vi.spyOn(performance, 'now');
    const ch = useApp.getState().project.selectedChannel;
    now.mockReturnValue(1000);
    handleMidiEvent({ type: 'on', pitch: 60, velocity: 0.7 });
    now.mockReturnValue(1250);
    handleMidiEvent({ type: 'off', pitch: 60 });
    now.mockReturnValue(1500);
    handleMidiEvent({ type: 'on', pitch: 67, velocity: 0.9 });
    now.mockReturnValue(1750);
    handleMidiEvent({ type: 'off', pitch: 67 });
    expect(useApp.getState().captureCount).toBe(2);

    const before = (currentPattern(useApp.getState().project)!.notes[ch] ?? []).length;
    now.mockReturnValue(2000);
    useApp.getState().captureMidi();
    const notes = currentPattern(useApp.getState().project)!.notes[ch]!.slice(before);
    expect(notes.map((n) => [n.pitch, n.start, n.len])).toEqual([
      [60, 0, 2],
      [67, 4, 2],
    ]);
    expect(useApp.getState().captureCount).toBe(0);
    // One undo removes the whole capture.
    useApp.getState().undo();
    expect((currentPattern(useApp.getState().project)!.notes[ch] ?? []).length).toBe(before);
    now.mockRestore();
  });

  it('computer-keyboard notes count too, and nothing captured says so', () => {
    useApp.getState().captureMidi();
    expect(useApp.getState().ui.toast).toMatch(/Nothing to capture/);
    captureKeyNote(64);
    expect(useApp.getState().captureCount).toBe(1);
  });

  it('grows the pattern for a long phrase played while stopped', () => {
    const now = vi.spyOn(performance, 'now');
    // 3 bars at 120 BPM = 6 s.
    now.mockReturnValue(0);
    handleMidiEvent({ type: 'on', pitch: 60, velocity: 0.7 });
    now.mockReturnValue(5900);
    handleMidiEvent({ type: 'on', pitch: 62, velocity: 0.7 });
    now.mockReturnValue(6000);
    handleMidiEvent({ type: 'off', pitch: 60 });
    handleMidiEvent({ type: 'off', pitch: 62 });
    const pattern = currentPattern(useApp.getState().project)!;
    pattern.bars = 1;
    useApp.getState().captureMidi();
    expect(currentPattern(useApp.getState().project)!.bars).toBe(3);
    now.mockRestore();
  });
});
