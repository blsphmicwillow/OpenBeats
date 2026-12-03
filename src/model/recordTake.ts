import type { Project } from './types';
import { TICKS_PER_STEP } from './audioClip';

/**
 * The first Playlist track with no pattern or audio clip over
 * [startTick, startTick + lengthTicks). Returns `project.tracks.length` when
 * every track is busy, meaning the caller should add a track.
 */
export function freeRecordingTrack(project: Project, startTick: number, lengthTicks: number): number {
  const end = startTick + Math.max(1, lengthTicks);
  const overlaps = (from: number, to: number) => from < end && to > startTick;
  for (let track = 0; track < project.tracks.length; track++) {
    const busy =
      project.clips.some(
        (c) => c.track === track && overlaps(c.start * TICKS_PER_STEP, (c.start + c.len) * TICKS_PER_STEP),
      ) || project.audioClips.some((c) => c.track === track && overlaps(c.start_tick, c.start_tick + c.length_ticks));
    if (!busy) return track;
  }
  return project.tracks.length;
}
