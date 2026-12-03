/**
 * Sample slicer: finds transients in a clip's audio and cuts the clip into
 * separate Playlist clips there (or on a grid). Slices are ordinary audio
 * clips, so they play on both engines and every clip tool works on them.
 */

import { secondsToTicks, TICKS_PER_STEP, type AudioClip } from './audioClip';
import { splitAudioClip } from './clipSplit';

export interface TransientOptions {
  /** 0 finds only strong hits, 1 finds faint ones too. */
  sensitivity: number;
  /** Shortest distance between two hits, in seconds. */
  minGapSec?: number;
}

const HOP = 256;
const FRAME = 512;
const SILENCE_DB = -60;

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

/** Onset times in seconds, in order, for a mono signal. */
export function detectTransients(samples: Float32Array, sr: number, options: TransientOptions): number[] {
  const sensitivity = Math.max(0, Math.min(1, options.sensitivity));
  const minGap = Math.max(0, options.minGapSec ?? 0.05);
  const frames = Math.max(0, Math.floor((samples.length - FRAME) / HOP) + 1);
  if (!frames) return [];

  const level = new Float64Array(frames);
  let loudest = -Infinity;
  for (let f = 0; f < frames; f++) {
    let sum = 0;
    const start = f * HOP;
    for (let i = start; i < start + FRAME; i++) sum += samples[i] * samples[i];
    level[f] = 10 * Math.log10(sum / FRAME + 1e-12);
    loudest = Math.max(loudest, level[f]);
  }

  // A hit is a sharp rise over the recent minimum, loud enough against the
  // loudest frame. Sensitivity lowers both bars.
  const riseDb = lerp(18, 4, sensitivity);
  const floorDb = Math.max(SILENCE_DB, loudest - lerp(24, 70, sensitivity));
  const rise = new Float64Array(frames);
  for (let f = 1; f < frames; f++) {
    const before = Math.min(level[f - 1], level[Math.max(0, f - 2)], level[Math.max(0, f - 3)]);
    rise[f] = level[f] >= floorDb ? level[f] - before : 0;
  }

  const out: number[] = [];
  let f = 1;
  while (f < frames) {
    if (rise[f] < riseDb) {
      f++;
      continue;
    }
    // Take the strongest frame of this run of rising frames.
    let best = f;
    while (f < frames && rise[f] >= riseDb) {
      if (rise[f] > rise[best]) best = f;
      f++;
    }
    // Refine to the first sample that reaches a quarter of the frame's peak,
    // searching from the frame before so an onset at a frame edge is kept.
    const from = Math.max(0, (best - 1) * HOP);
    const to = Math.min(samples.length, best * HOP + FRAME);
    let peak = 0;
    for (let i = from; i < to; i++) peak = Math.max(peak, Math.abs(samples[i]));
    let at = from;
    while (at < to && Math.abs(samples[at]) < peak * 0.25) at++;
    const time = at / sr;
    if (!out.length || time - out[out.length - 1] >= minGap) out.push(time);
  }
  return out;
}

/**
 * Timeline ticks to cut `clip` at, from onset times in its source audio.
 * Only cuts strictly inside the clip window are kept.
 */
export function transientSliceTicks(clip: AudioClip, onsetsSec: number[], bpm: number): number[] {
  const offset = Math.max(0, clip.source_offset_ticks ?? 0);
  const start = clip.start_tick;
  const end = clip.start_tick + clip.length_ticks;
  const ticks = onsetsSec
    .map((sec) => start + Math.round(secondsToTicks(sec, bpm)) - offset)
    .filter((tick) => tick > start && tick < end);
  return [...new Set(ticks)].sort((a, b) => a - b);
}

/** Cuts every `everySteps` steps from the clip start. */
export function gridSliceTicks(clip: AudioClip, everySteps: number): number[] {
  const every = Math.max(1, Math.round(everySteps * TICKS_PER_STEP));
  const out: number[] = [];
  for (let tick = clip.start_tick + every; tick < clip.start_tick + clip.length_ticks; tick += every) out.push(tick);
  return out;
}

/** Splits `clip` at each tick (any order, duplicates ignored) into contiguous clips. */
export function sliceAudioClip(clip: AudioClip, ticks: number[], nextId: () => string): AudioClip[] {
  const cuts = [...new Set(ticks.map(Math.round))].sort((a, b) => a - b);
  const out: AudioClip[] = [];
  let rest: AudioClip = clip;
  for (const tick of cuts) {
    const parts = splitAudioClip(rest, tick, nextId);
    if (!parts) continue;
    out.push(parts[0]);
    rest = parts[1];
  }
  if (rest === clip) return [{ ...clip }];
  out.push(rest);
  return out;
}

/** Moves each slice's start to the nearest `gridSteps` line; its audio and length stay. */
export function quantizeSlices(slices: AudioClip[], gridSteps: number): AudioClip[] {
  const grid = Math.max(1, Math.round(gridSteps * TICKS_PER_STEP));
  return slices.map((slice) => ({ ...slice, start_tick: Math.max(0, Math.round(slice.start_tick / grid) * grid) }));
}
