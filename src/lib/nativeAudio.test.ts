import { describe, expect, it } from 'vitest';
import { buildPlaybackSnapshot, interleavePreview } from './nativeAudio';
import { blankProject, note } from '../model/defaults';

function fakeBuffer(channels: Float32Array[], sampleRate = 48_000): AudioBuffer {
  return {
    numberOfChannels: channels.length,
    length: channels[0]?.length ?? 0,
    sampleRate,
    getChannelData: (channel: number) => channels[channel],
  } as unknown as AudioBuffer;
}

describe('native sample preview', () => {
  it('interleaves stereo frames for the PCM command', () => {
    const buffer = fakeBuffer([
      new Float32Array([1, 2, 3]),
      new Float32Array([10, 20, 30]),
    ]);
    const preview = interleavePreview(buffer);

    expect(preview.channels).toBe(2);
    expect(preview.frames).toBe(3);
    expect(Array.from(preview.pcm)).toEqual([1, 10, 2, 20, 3, 30]);
  });

  it('trims long samples to the preview limit', () => {
    const buffer = fakeBuffer([new Float32Array(96_000)], 48_000);
    const preview = interleavePreview(buffer, 1);

    expect(preview.frames).toBe(48_000);
    expect(preview.pcm).toHaveLength(48_000);
  });
});

describe('native playback snapshot freezes', () => {
  function frozenSong() {
    const project = blankProject();
    const kick = project.channels.find((channel) => channel.mixer === 1)!;
    project.patterns[0].notes = { [kick.id]: [note(36, 0, 1, 1)] };
    project.clips = [{ id: 'clip-1', pattern: project.patterns[0].id, track: 0, start: 0, len: 16 }];
    project.strips[1].frozen = {
      media_ref: {
        path: 'idb://openbeats-media/abc',
        hash: 'a'.repeat(64),
        mime: 'audio/wav',
        bytes: 1024,
        name: 'Kick (frozen).wav',
      },
      sample_id: 'frozen-sample',
      engine: 'native',
      fingerprint: '0123456789abcdef',
      frozen_at: 1,
    };
    return { project, kick };
  }

  it('lists frozen media, drops inserts and notes, and keeps the mixer route', () => {
    const { project, kick } = frozenSong();
    const snapshot = buildPlaybackSnapshot(project, true, 0);

    expect(snapshot.frozen_strips).toEqual([
      { strip_id: 1, media_hash: 'a'.repeat(64), media_ext: 'wav' },
    ]);
    const channel = snapshot.channels.find((candidate) => candidate.id === kick.id)!;
    expect(channel.inserts).toEqual([]);
    expect(channel.automation).toEqual([]);
    expect(snapshot.patterns[0].notes.some((event) => event.channel === kick.id)).toBe(false);
  });

  it('plays frozen strips live in Pattern mode', () => {
    const { project, kick } = frozenSong();
    const snapshot = buildPlaybackSnapshot(project, false, 0);

    expect(snapshot.frozen_strips).toEqual([]);
    expect(snapshot.notes.some((event) => event.channel === kick.id)).toBe(true);
    const channel = snapshot.channels.find((candidate) => candidate.id === kick.id)!;
    expect(channel.inserts).toEqual([]);
  });
});
