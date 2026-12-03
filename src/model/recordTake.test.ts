import { describe, expect, it } from 'vitest';
import { blankProject } from './defaults';
import { TICKS_PER_STEP, type AudioClip } from './audioClip';
import { freeRecordingTrack } from './recordTake';

const audio = (track: number, start_tick: number, length_ticks: number) =>
  ({ id: `a${track}${start_tick}`, track, start_tick, length_ticks }) as AudioClip;

describe('freeRecordingTrack', () => {
  it('picks the first track with nothing over the take', () => {
    const project = blankProject();
    project.clips = [{ id: 'c', pattern: project.patterns[0].id, track: 0, start: 0, len: 16 }];
    project.audioClips = [audio(1, 0, 64 * TICKS_PER_STEP)];
    expect(freeRecordingTrack(project, 0, 8 * TICKS_PER_STEP)).toBe(2);
  });

  it('reuses a track whose clips end before the take or start after it', () => {
    const project = blankProject();
    project.clips = [{ id: 'c', pattern: project.patterns[0].id, track: 0, start: 0, len: 16 }];
    project.audioClips = [audio(0, 64 * TICKS_PER_STEP, TICKS_PER_STEP)];
    expect(freeRecordingTrack(project, 16 * TICKS_PER_STEP, 48 * TICKS_PER_STEP)).toBe(0);
  });

  it('returns the track count when every track is busy', () => {
    const project = blankProject();
    project.audioClips = project.tracks.map((_, i) => audio(i, 0, 1000));
    expect(freeRecordingTrack(project, 10, 10)).toBe(project.tracks.length);
  });
});
