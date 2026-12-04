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
  /** follow[track][scene]: what happens after a slot has played for a while (null = keep looping). */
  follow: (FollowAction | null)[][];
}

/**
 * A follow action: after `bars` bars, the track moves on by itself. `next`
 * and `previous` wrap around the filled slots of the column, `other` picks a
 * random filled slot that is not this one, `again` restarts this slot.
 */
export type FollowKind = 'next' | 'previous' | 'first' | 'random' | 'other' | 'again' | 'stop';
export const FOLLOW_KINDS: FollowKind[] = ['next', 'previous', 'first', 'random', 'other', 'again', 'stop'];
export const FOLLOW_BARS = [1, 2, 4, 8, 16] as const;

export interface FollowAction {
  action: FollowKind;
  bars: number;
}

export interface LiveSlot {
  pattern: string;
  /** Global step where this loop started. */
  start: number;
  /** Scene the slot was launched from, so follow actions know where they are. */
  scene?: number;
}

export interface SessionLive {
  /** Per track: what plays now. */
  active: (LiveSlot | null)[];
  /** Per track: a pattern to launch, null to stop, undefined for no change. */
  queued: (string | null | undefined)[];
  /** Per track: the scene of the queued pattern, when known. */
  queuedScene?: (number | undefined)[];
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
  const follow: (FollowAction | null)[][] = [];
  for (let t = 0; t < tracks; t++) {
    const col = Array.isArray(input.follow?.[t]) ? (input.follow![t] as unknown[]) : [];
    follow.push(Array.from({ length: scenes }, (_, s) => normalizeFollow(col[s])));
  }
  return { scenes, slots, quantize, follow };
}

export function normalizeFollow(raw: unknown): FollowAction | null {
  if (!raw || typeof raw !== 'object') return null;
  const input = raw as Partial<FollowAction>;
  if (!FOLLOW_KINDS.includes(input.action as FollowKind)) return null;
  const bars = Math.round(Number(input.bars));
  return { action: input.action as FollowKind, bars: Number.isFinite(bars) ? Math.max(1, Math.min(64, bars)) : 4 };
}

/** Sets or clears (null) a slot's follow action. */
export function setFollow(grid: SessionGrid, track: number, scene: number, follow: FollowAction | null): SessionGrid {
  const next = normalizeSession(grid, Math.max(grid.slots.length, track + 1));
  if (scene < next.scenes) next.follow[track][scene] = normalizeFollow(follow);
  return next;
}

/** Puts `pattern` (or null to clear) in a slot, growing the grid as needed. */
export function setSlot(grid: SessionGrid, track: number, scene: number, pattern: string | null): SessionGrid {
  const scenes = Math.min(MAX_SCENES, Math.max(grid.scenes, scene + 1));
  const next = normalizeSession({ ...grid, scenes }, Math.max(grid.slots.length, track + 1));
  if (scene < scenes) {
    next.slots[track][scene] = pattern;
    if (!pattern) next.follow[track][scene] = null;
  }
  return next;
}

export function emptyLive(tracks: number): SessionLive {
  return { active: new Array(tracks).fill(null), queued: new Array(tracks).fill(undefined) };
}

function withTracks(live: SessionLive, tracks: number): SessionLive {
  const active = [...live.active];
  const queued = [...live.queued];
  const queuedScene = [...(live.queuedScene ?? [])];
  while (active.length < tracks) active.push(null);
  while (queued.length < tracks) queued.push(undefined);
  while (queuedScene.length < tracks) queuedScene.push(undefined);
  return { active, queued, queuedScene };
}

export function queueSlot(live: SessionLive, track: number, pattern: string, scene?: number): SessionLive {
  const next = withTracks(live, track + 1);
  next.queued[track] = pattern;
  next.queuedScene![track] = scene;
  return next;
}

export function queueStop(live: SessionLive, track: number): SessionLive {
  const next = withTracks(live, track + 1);
  next.queued[track] = null;
  next.queuedScene![track] = undefined;
  return next;
}

/** Queues a whole row: filled slots launch, empty ones stop their track. */
export function queueScene(live: SessionLive, grid: SessionGrid, scene: number): SessionLive {
  const next = withTracks(live, grid.slots.length);
  grid.slots.forEach((col, track) => {
    next.queued[track] = col[scene] ?? null;
    next.queuedScene![track] = col[scene] ? scene : undefined;
  });
  return next;
}

export function queueStopAll(live: SessionLive): SessionLive {
  return { active: [...live.active], queued: live.active.map(() => null), queuedScene: live.active.map(() => undefined) };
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
      return queued === null ? null : { pattern: queued, start: step, scene: live.queuedScene?.[track] };
    }),
    queued: live.queued.map(() => undefined),
    queuedScene: live.queued.map(() => undefined),
  };
}

/** The scene a follow action moves to from `scene`, or null to stop the track. */
export function followTarget(
  grid: SessionGrid,
  track: number,
  scene: number,
  action: FollowKind,
  random: () => number = Math.random,
): number | null {
  const filled: number[] = [];
  (grid.slots[track] ?? []).forEach((id, index) => {
    if (id) filled.push(index);
  });
  if (action === 'stop' || filled.length === 0) return null;
  const pick = (from: number[]) => from[Math.min(from.length - 1, Math.floor(random() * from.length))];
  switch (action) {
    case 'again':
      return scene;
    case 'first':
      return filled[0];
    case 'next':
      return filled.find((index) => index > scene) ?? filled[0];
    case 'previous':
      return [...filled].reverse().find((index) => index < scene) ?? filled[filled.length - 1];
    case 'random':
      return pick(filled);
    case 'other': {
      const others = filled.filter((index) => index !== scene);
      return others.length ? pick(others) : scene;
    }
  }
}

/**
 * Fires follow actions that are due at `step`: a slot launched at `start`
 * with an action after N bars moves on at `start + N bars`. A launch the user
 * queued for the track wins over its follow action.
 */
export function applyFollowActions(
  live: SessionLive,
  grid: SessionGrid,
  step: number,
  stepsPerBar: number,
  random: () => number = Math.random,
): SessionLive {
  let next: SessionLive | null = null;
  live.active.forEach((slot, track) => {
    if (!slot || slot.scene === undefined || live.queued[track] !== undefined) return;
    const follow = grid.follow[track]?.[slot.scene];
    if (!follow || step - slot.start !== follow.bars * stepsPerBar) return;
    const target = followTarget(grid, track, slot.scene, follow.action, random);
    next ??= withTracks(live, live.active.length);
    const pattern = target === null ? null : grid.slots[track]?.[target] ?? null;
    next.active[track] = pattern === null || target === null ? null : { pattern, start: step, scene: target };
  });
  return next ?? live;
}

/* ------------------------------------------------------------------ */
/* Capturing a performance into the Playlist                          */
/* ------------------------------------------------------------------ */

export interface CaptureSpan {
  track: number;
  pattern: string;
  start: number;
  /** Exclusive end step; undefined while the slot still plays. */
  end?: number;
}

/** Records what changed between two live states at `step`. */
export function captureChanges(spans: CaptureSpan[], before: SessionLive, after: SessionLive, step: number): CaptureSpan[] {
  const tracks = Math.max(before.active.length, after.active.length);
  let out = spans;
  for (let track = 0; track < tracks; track++) {
    const a = before.active[track] ?? null;
    const b = after.active[track] ?? null;
    if (a === b || (a && b && a.pattern === b.pattern && a.start === b.start)) continue;
    if (out === spans) out = spans.map((span) => ({ ...span }));
    for (const span of out) if (span.track === track && span.end === undefined) span.end = step;
    if (b) out.push({ track, pattern: b.pattern, start: step });
  }
  return out;
}

/** Closes every open span at `step` (when the performance stops). */
export function closeCapture(spans: CaptureSpan[], step: number): CaptureSpan[] {
  return spans.map((span) => (span.end === undefined ? { ...span, end: step } : span)).filter((span) => span.end! > span.start);
}

/**
 * Turns captured spans into Playlist clips placed from `at` (a song step),
 * keeping their relative timing. The first captured bar lands on `at`.
 */
export function captureToClips(
  spans: CaptureSpan[],
  at: number,
  stepsPerBar: number,
): { track: number; pattern: string; start: number; len: number }[] {
  const closed = spans.filter((span) => span.end !== undefined && span.end > span.start);
  if (!closed.length) return [];
  const first = Math.min(...closed.map((span) => span.start));
  const origin = first - (first % stepsPerBar);
  return closed
    .map((span) => ({ track: span.track, pattern: span.pattern, start: at + span.start - origin, len: span.end! - span.start }))
    .sort((a, b) => a.start - b.start || a.track - b.track);
}

/** Note events every active loop plays at global `step`. */
export function eventsAtSessionStep(project: Project, live: SessionLive, step: number): VoiceEvent[] {
  const out: VoiceEvent[] = [];
  live.active.forEach((slot, track) => {
    if (!slot || step < slot.start) return;
    if (project.tracks[track]?.mute) return;
    const length = patternSteps(project, slot.pattern);
    if (!length) return;
    const played = step - slot.start;
    out.push(...eventsAtPatternStep(project, slot.pattern, played % length, Math.floor(played / length), `s${track}`));
  });
  return out;
}
