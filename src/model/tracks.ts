/**
 * Playlist track order. Pattern clips, audio clips and Session view columns
 * all point at tracks by index, so every reorder or removal remaps all three.
 * These functions mutate the project they get (use them inside patchProject).
 */
import { normalizeSession } from './session';
import type { Project } from './types';

/**
 * Puts the tracks in a new order: `order[newIndex] = oldIndex`, a
 * permutation of every index. Anything that is not a permutation is ignored.
 */
export function reorderTracks(p: Project, order: number[]): void {
  const count = p.tracks.length;
  if (order.length !== count || new Set(order).size !== count || order.some((i) => !(i >= 0 && i < count))) return;
  if (order.every((old, index) => old === index)) return;
  const newIndex = new Array<number>(count);
  order.forEach((old, index) => {
    newIndex[old] = index;
  });
  p.tracks = order.map((old) => p.tracks[old]);
  for (const clip of p.clips) clip.track = newIndex[clip.track] ?? clip.track;
  for (const clip of p.audioClips) clip.track = newIndex[clip.track] ?? clip.track;
  const session = normalizeSession(p.session, count);
  p.session = {
    ...session,
    slots: order.map((old) => session.slots[old]),
    follow: order.map((old) => session.follow[old]),
  };
}

/** Moves one track to `to`, shifting the ones in between. */
export function moveTrack(p: Project, from: number, to: number): void {
  const count = p.tracks.length;
  if (from < 0 || from >= count) return;
  const target = Math.max(0, Math.min(count - 1, to));
  const order = Array.from({ length: count }, (_, i) => i);
  order.splice(from, 1);
  order.splice(target, 0, from);
  reorderTracks(p, order);
}

/**
 * Removes a track with its pattern and audio clips and its Session column.
 * Tracks after it move up one. The last track is never removed.
 */
export function removeTrackAt(p: Project, index: number): void {
  if (p.tracks.length <= 1 || index < 0 || index >= p.tracks.length) return;
  const session = normalizeSession(p.session, p.tracks.length);
  p.tracks.splice(index, 1);
  p.clips = p.clips.filter((c) => c.track !== index).map((c) => (c.track > index ? { ...c, track: c.track - 1 } : c));
  p.audioClips = p.audioClips
    .filter((c) => c.track !== index)
    .map((c) => (c.track > index ? { ...c, track: c.track - 1 } : c));
  session.slots.splice(index, 1);
  session.follow.splice(index, 1);
  p.session = session;
}
