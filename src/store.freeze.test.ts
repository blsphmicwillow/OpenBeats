import { beforeEach, describe, expect, it, vi } from 'vitest';
import { blankProject } from './model/defaults';

vi.mock('./audio/export', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./audio/export')>();
  return {
    ...actual,
    renderStripPreFader: vi.fn(async () => {
      const lanes = [new Float32Array(128), new Float32Array(128)];
      return {
        numberOfChannels: 2,
        length: 128,
        sampleRate: 44_100,
        duration: 128 / 44_100,
        getChannelData: (channel: number) => lanes[channel],
      } as unknown as AudioBuffer;
    }),
  };
});

vi.mock('./audio/mediaStore', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./audio/mediaStore')>();
  return {
    ...actual,
    putSample: vi.fn(async (input: { bytes: ArrayBuffer; name: string }) => ({
      path: `idb://openbeats-media/${'a'.repeat(64)}`,
      hash: 'a'.repeat(64),
      mime: 'audio/wav',
      bytes: input.bytes.byteLength,
      name: input.name,
    })),
  };
});

vi.mock('./audio/waveformClient', () => ({
  buildPeaksOffThread: vi.fn(async () => []),
}));

import { useApp } from './store';

class FakeOfflineContext {
  createBuffer(channels: number, length: number, sampleRate: number): AudioBuffer {
    const lanes = Array.from({ length: channels }, () => new Float32Array(length));
    return {
      numberOfChannels: channels,
      length,
      sampleRate,
      duration: length / sampleRate,
      getChannelData: (channel: number) => lanes[channel],
    } as unknown as AudioBuffer;
  }
}

beforeEach(() => {
  (window as unknown as { OfflineAudioContext: unknown }).OfflineAudioContext = FakeOfflineContext;
  const project = blankProject();
  useApp.setState((state) => ({
    project,
    history: { past: [], future: [] },
    transport: { ...state.transport, playing: false, step: 0, songMode: true },
    ui: { ...state.ui, freezing: null, toast: null },
  }));
});

describe('freeze store actions', () => {
  it('freezes a channel strip and undo restores the live strip', async () => {
    const before = structuredClone(useApp.getState().project);
    const ok = await useApp.getState().freezeStrip(1);

    expect(ok).toBe(true);
    const frozen = useApp.getState().project.strips[1].frozen;
    expect(frozen?.engine).toBe('web');
    expect(frozen?.media_ref.name).toBe('Kick (frozen).wav');
    expect(useApp.getState().ui.freezing).toBeNull();

    useApp.getState().undo();
    expect(useApp.getState().project).toEqual(before);
  });

  it('unfreezes and undo restores the freeze', async () => {
    await useApp.getState().freezeStrip(1);
    const frozen = structuredClone(useApp.getState().project.strips[1].frozen);
    expect(frozen).not.toBeNull();

    useApp.getState().unfreezeStrip(1);
    expect(useApp.getState().project.strips[1].frozen).toBeNull();

    useApp.getState().undo();
    expect(useApp.getState().project.strips[1].frozen).toEqual(frozen);
  });

  it('refuses the master strip without rendering', async () => {
    const ok = await useApp.getState().freezeStrip(0);
    expect(ok).toBe(false);
    expect(useApp.getState().ui.toast).toContain('master');
    expect(useApp.getState().project.strips[0].frozen).toBeUndefined();
  });

  it('copies a freeze to a new Playlist track and clears the strip freeze', async () => {
    await useApp.getState().freezeStrip(1);
    const frozen = useApp.getState().project.strips[1].frozen!;
    const tracks = useApp.getState().project.tracks.length;

    useApp.getState().convertFreezeToAudio(1);

    const project = useApp.getState().project;
    expect(project.strips[1].frozen).toBeNull();
    expect(project.tracks).toHaveLength(tracks + 1);
    const clip = project.audioClips.find((candidate) => candidate.media_ref.hash === frozen.media_ref.hash);
    expect(clip).toBeDefined();
    expect(clip?.start_tick).toBe(0);

    useApp.getState().undo();
    expect(useApp.getState().project.strips[1].frozen).toEqual(frozen);
    expect(useApp.getState().project.audioClips).toHaveLength(0);
  });
});
