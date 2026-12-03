import { describe, expect, it } from 'vitest';
import { TICKS_PER_STEP, ticksToSeconds, type AudioClip } from './audioClip';
import { detectTransients, gridSliceTicks, quantizeSlices, sliceAudioClip, transientSliceTicks } from './slicer';

const SR = 44_100;

/** Silence with decaying noise bursts at `times` (seconds) and peak `levels`. */
function hits(times: number[], levels: number[], seconds = 2): Float32Array {
  const out = new Float32Array(SR * seconds);
  let seed = 7;
  const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647) * 2 - 1;
  times.forEach((t, k) => {
    const start = Math.round(t * SR);
    for (let i = 0; i < SR * 0.12 && start + i < out.length; i++) {
      out[start + i] += levels[k] * rand() * Math.exp(-i / (SR * 0.02));
    }
  });
  // A little noise floor so the detector never sees perfect silence.
  for (let i = 0; i < out.length; i++) out[i] += rand() * 1e-4;
  return out;
}

const clip = (over: Partial<AudioClip> = {}): AudioClip => ({
  id: 'c',
  sample_id: 's',
  media_ref: { hash: 'h', name: 'loop.wav', mime: 'audio/wav' } as AudioClip['media_ref'],
  start_tick: 16 * TICKS_PER_STEP,
  length_ticks: 32 * TICKS_PER_STEP,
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
  track: 0,
  ...over,
});

describe('detectTransients', () => {
  it('finds each hit within 10 ms', () => {
    const times = [0.25, 0.5, 1.0, 1.5];
    const found = detectTransients(hits(times, [0.8, 0.8, 0.8, 0.8]), SR, { sensitivity: 0.5 });
    expect(found).toHaveLength(times.length);
    found.forEach((t, i) => expect(Math.abs(t - times[i])).toBeLessThan(0.01));
  });

  it('finds quiet hits only at higher sensitivity', () => {
    const audio = hits([0.25, 0.75, 1.25], [0.9, 0.02, 0.9]);
    expect(detectTransients(audio, SR, { sensitivity: 0.1 }).length).toBe(2);
    expect(detectTransients(audio, SR, { sensitivity: 0.95 }).length).toBe(3);
  });

  it('keeps hits at least minGap apart', () => {
    const audio = hits([0.5, 0.53], [0.8, 0.8]);
    expect(detectTransients(audio, SR, { sensitivity: 0.9, minGapSec: 0.08 })).toHaveLength(1);
  });

  it('finds nothing in silence', () => {
    expect(detectTransients(new Float32Array(SR), SR, { sensitivity: 1 })).toEqual([]);
  });
});

describe('slicing a clip', () => {
  const bpm = 120;

  it('maps source transients onto the timeline inside the clip window', () => {
    // At 120 BPM one step is 0.125 s. Offset the clip by 4 steps of source.
    const c = clip({ source_offset_ticks: 4 * TICKS_PER_STEP });
    const ticks = transientSliceTicks(c, [0.25, 0.5 + 0.0001, 1.0, 99], bpm);
    // 0.25 s is source step 2: before the window, dropped. 0.5 s → step 4 = clip start, dropped.
    expect(ticks).toEqual([c.start_tick + 4 * TICKS_PER_STEP]);
  });

  it('slices on a grid', () => {
    expect(gridSliceTicks(clip(), 8)).toEqual([24, 32, 40].map((s) => s * TICKS_PER_STEP));
  });

  it('splits into contiguous clips that keep the audio in place', () => {
    const c = clip();
    const parts = sliceAudioClip(c, [40 * TICKS_PER_STEP, 24 * TICKS_PER_STEP, 24 * TICKS_PER_STEP], (() => {
      let n = 0;
      return () => `p${n++}`;
    })());
    expect(parts.map((p) => [p.start_tick / TICKS_PER_STEP, p.length_ticks / TICKS_PER_STEP])).toEqual([
      [16, 8],
      [24, 16],
      [40, 8],
    ]);
    parts.forEach((p) => expect(p.source_offset_ticks).toBe(p.start_tick - c.start_tick));
    expect(new Set(parts.map((p) => p.id)).size).toBe(3);
    expect(ticksToSeconds(parts[1].source_offset_ticks, bpm)).toBe(1);
  });

  it('snaps each slice start to the grid without changing its audio', () => {
    const parts = [
      clip({ id: 'a', start_tick: 16 * TICKS_PER_STEP + 10, length_ticks: 500 }),
      clip({ id: 'b', start_tick: 23 * TICKS_PER_STEP + 70, length_ticks: 500, source_offset_ticks: 99 }),
    ];
    const snapped = quantizeSlices(parts, 4);
    expect(snapped.map((p) => p.start_tick)).toEqual([16 * TICKS_PER_STEP, 24 * TICKS_PER_STEP]);
    expect(snapped[1].source_offset_ticks).toBe(99);
    expect(snapped[1].length_ticks).toBe(500);
  });
});
