/**
 * Session view (clip launcher): a grid of pattern slots, one column per
 * Playlist track and one row per scene. Launching is quantized: a queued slot
 * starts on the next boundary, and each track plays at most one slot at a time,
 * looped from the step where it started.
 *
 * The slot grid is saved with the project; what is playing or queued is
 * runtime state and never saved.
 */

import { eventsAtPatternStep, patternSteps, type VoiceEvent } from '../audio/sequencer';
import type { Project } from './types';

export interface SessionGrid {
  /** Number of scenes (rows). */
  scenes: number;
  /** slots[track][scene] = pattern id or null. */
  slots: (string | null)[][];
  /** Launch quantize in steps: 1 (1/16), 4 (beat) or 16 (bar). */
  quantize: number;
}

export interface LiveSlot {
  pattern: string;
  /** Global step where this loop started. */
  start: number;
}

export interface SessionLive {
  /** Per track: what plays now. */
  active: (LiveSlot | null)[];
  /** Per track: a pattern to launch, null to stop, undefined for no change. */
  queued: (string | null | undefined)[];
}

const DEFAULT_SCENES = 4;
export const LAUNCH_QUANTIZE = [1, 4, 16] as const;
const MAX_SCENES = 64;

export function normalizeSession(raw: unknown, tracks: number): SessionGrid {
  const input = (raw && typeof raw === 'object' ? raw : {}) as Partial<SessionGrid>;
  const scenes = Math.max(
    1,
    Math.min(MAX_SCENES, Number.isInteger(input.scenes) ? (input.scenes as number) : DEFAULT_SCENES),
  );
  const slots: (string | null)[][] = [];
  for (let t = 0; t < tracks; t++) {
    const col = Array.isArray(input.slots?.[t]) ? (input.slots![t] as unknown[]) : [];
    slots.push(Array.from({ length: scenes }, (_, s) => (typeof col[s] === 'string' ? (col[s] as string) : null)));
  }
  const quantize = LAUNCH_QUANTIZE.includes(input.quantize as 1 | 4 | 16) ? (input.quantize as number) : 16;
  return { scenes, slots, quantize };
}

/** Puts `pattern` (or null to clear) in a slot, growing the grid as needed. */
export function setSlot(grid: SessionGrid, track: number, scene: number, pattern: string | null): SessionGrid {
  const scenes = Math.min(MAX_SCENES, Math.max(grid.scenes, scene + 1));
  const next = normalizeSession({ ...grid, scenes }, Math.max(grid.slots.length, track + 1));
  if (scene < scenes) next.slots[track][scene] = pattern;
  return next;
}

export function emptyLive(tracks: number): SessionLive {
  return { active: new Array(tracks).fill(null), queued: new Array(tracks).fill(undefined) };
}

function withTracks(live: SessionLive, tracks: number): SessionLive {
  const active = [...live.active];
  const queued = [...live.queued];
  while (active.length < tracks) active.push(null);
  while (queued.length < tracks) queued.push(undefined);
  return { active, queued };
}

export function queueSlot(live: SessionLive, track: number, pattern: string): SessionLive {
  const next = withTracks(live, track + 1);
  next.queued[track] = pattern;
  return next;
}

export function queueStop(live: SessionLive, track: number): SessionLive {
  const next = withTracks(live, track + 1);
  next.queued[track] = null;
  return next;
}

/** Queues a whole row: filled slots launch, empty ones stop their track. */
export function queueScene(live: SessionLive, grid: SessionGrid, scene: number): SessionLive {
  const next = withTracks(live, grid.slots.length);
  grid.slots.forEach((col, track) => {
    next.queued[track] = col[scene] ?? null;
  });
  return next;
}

export function queueStopAll(live: SessionLive): SessionLive {
  return { active: [...live.active], queued: live.active.map(() => null) };
}

export function hasQueued(live: SessionLive): boolean {
  return live.queued.some((q) => q !== undefined);
}

/** Applies queued launches when `step` is on a `quantize` boundary (0 or 1 = every step). */
export function advanceSession(live: SessionLive, step: number, quantize: number): SessionLive {
  const q = Math.max(1, Math.round(quantize));
  if (step % q !== 0 || !hasQueued(live)) return live;
  return {
    active: live.active.map((current, track) => {
      const queued = live.queued[track];
      if (queued === undefined) return current;
      return queued === null ? null : { pattern: queued, start: step };
    }),
    queued: live.queued.map(() => undefined),
  };
}

/** Note events every active loop plays at global `step`. */
export function eventsAtSessionStep(project: Project, live: SessionLive, step: number): VoiceEvent[] {
  const out: VoiceEvent[] = [];
  live.active.forEach((slot, track) => {
    if (!slot || step < slot.start) return;
    if (project.tracks[track]?.mute) return;
    const length = patternSteps(project, slot.pattern);
    if (!length) return;
    out.push(...eventsAtPatternStep(project, slot.pattern, (step - slot.start) % length));
  });
  return out;
}
