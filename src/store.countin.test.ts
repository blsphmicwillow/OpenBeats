import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { blankProject } from './model/defaults';
import { useApp } from './store';

describe('recording count-in', () => {
  let played = 0;
  const realPlay = useApp.getState().play;

  beforeEach(() => {
    vi.useFakeTimers();
    played = 0;
    const project = blankProject();
    project.bpm = 120;
    useApp.setState((s) => ({
      project,
      initAudio: async () => false,
      settings: { ...s.settings, countInBars: 1 },
      transport: { ...s.transport, playing: false, record: true, recordAudio: false, sessionMode: false, countIn: null },
    }));
  });

  afterEach(() => {
    useApp.getState().stop();
    vi.useRealTimers();
    useApp.setState({ play: realPlay });
  });

  it('counts down one bar before starting playback', async () => {
    const play = useApp.getState().play;
    useApp.setState({
      play: (from?: number) => {
        played += 1;
        play(from);
      },
    });
    useApp.getState().play();
    expect(useApp.getState().transport.countIn).toBe(4);
    await vi.advanceTimersByTimeAsync(600);
    expect(useApp.getState().transport.countIn).toBe(3);
    await vi.advanceTimersByTimeAsync(1500);
    expect(useApp.getState().transport.countIn).toBeNull();
    // The count-in's own play() call goes through without counting again.
    expect(played).toBe(2);
  });

  it('togglePlay during the count-in cancels it', async () => {
    useApp.getState().play();
    expect(useApp.getState().transport.countIn).toBe(4);
    useApp.getState().togglePlay();
    expect(useApp.getState().transport.countIn).toBeNull();
    await vi.advanceTimersByTimeAsync(3000);
    expect(useApp.getState().transport.countIn).toBeNull();
    expect(useApp.getState().transport.playing).toBe(false);
  });

  it('does not count in when the count-in is off or nothing is armed', () => {
    useApp.setState((s) => ({ settings: { ...s.settings, countInBars: 0 } }));
    useApp.getState().play();
    expect(useApp.getState().transport.countIn).toBeNull();
    useApp.getState().stop();
    useApp.setState((s) => ({ settings: { ...s.settings, countInBars: 2 }, transport: { ...s.transport, record: false } }));
    useApp.getState().play();
    expect(useApp.getState().transport.countIn).toBeNull();
  });
});
