import { describe, expect, it } from 'vitest';
import { blankProject } from './model/defaults';
import { TICKS_PER_STEP, type AudioClip } from './model/audioClip';
import { useApp } from './store';

describe('sliceAudioClipAt', () => {
  it('replaces the clip with its slices as one undo step', () => {
    const project = blankProject();
    const clip = {
      id: 'loop',
      sample_id: 's',
      media_ref: { hash: 'h', name: 'loop.wav', mime: 'audio/wav' },
      start_tick: 0,
      length_ticks: 16 * TICKS_PER_STEP,
      source_offset_ticks: 0,
      gain: 1,
      pan: 0,
      pitch_cents: 0,
      stretch_ratio: 1,
      fade_in: 0,
      fade_out: 0,
      reversed: false,
      normalized: false,
      loop_mode: 'off',
      name: 'loop',
      track: 1,
    } as AudioClip;
    project.audioClips = [clip];
    useApp.setState({ project, history: { past: [], future: [] } });

    const ids = useApp.getState().sliceAudioClipAt('loop', [4 * TICKS_PER_STEP + 30, 8 * TICKS_PER_STEP], 4);
    const state = useApp.getState();
    expect(ids).toHaveLength(3);
    expect(state.project.audioClips.map((c) => c.start_tick / TICKS_PER_STEP)).toEqual([0, 4, 8]);
    expect(state.project.audioClips.every((c) => c.track === 1)).toBe(true);
    expect(state.history.past).toHaveLength(1);
    state.undo();
    expect(useApp.getState().project.audioClips.map((c) => c.id)).toEqual(['loop']);
  });

  it('does nothing without a cut inside the clip', () => {
    useApp.setState((s) => ({ history: { past: [], future: [] }, project: { ...s.project } }));
    expect(useApp.getState().sliceAudioClipAt('loop', [0])).toEqual([]);
    expect(useApp.getState().history.past).toHaveLength(0);
  });
});
