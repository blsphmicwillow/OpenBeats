/**
 * Master analysis maths shared by both engines: ITU-R BS.1770 loudness
 * (K-weighting and the EBU R128 gates), sample peak, stereo correlation and a
 * log-frequency spectrum. Everything here is pure; the analyzer panel feeds it
 * the latest stretch of master audio a few times a second.
 */

import { fft } from './clipDsp';

interface Biquad {
  b0: number;
  b1: number;
  b2: number;
  a1: number;
  a2: number;
}

/** The two BS.1770 pre-filter stages, derived for any sample rate. */
function kWeightingStages(sr: number): [Biquad, Biquad] {
  // Stage 1: the head-related high shelf (+4 dB above ~1.7 kHz).
  let K = Math.tan((Math.PI * 1681.974450955533) / sr);
  let Q = 0.7071752369554196;
  const Vh = 10 ** (3.999843853973347 / 20);
  const Vb = Vh ** 0.4996667741545416;
  let a0 = 1 + K / Q + K * K;
  const shelf: Biquad = {
    b0: (Vh + (Vb * K) / Q + K * K) / a0,
    b1: (2 * (K * K - Vh)) / a0,
    b2: (Vh - (Vb * K) / Q + K * K) / a0,
    a1: (2 * (K * K - 1)) / a0,
    a2: (1 - K / Q + K * K) / a0,
  };
  // Stage 2: the RLB high-pass at ~38 Hz.
  K = Math.tan((Math.PI * 38.13547087602444) / sr);
  Q = 0.5003270373238773;
  a0 = 1 + K / Q + K * K;
  const highpass: Biquad = { b0: 1, b1: -2, b2: 1, a1: (2 * (K * K - 1)) / a0, a2: (1 - K / Q + K * K) / a0 };
  return [shelf, highpass];
}

function runBiquad(input: Float32Array, f: Biquad): Float32Array {
  const out = new Float32Array(input.length);
  let x1 = 0;
  let x2 = 0;
  let y1 = 0;
  let y2 = 0;
  for (let i = 0; i < input.length; i++) {
    const x = input[i];
    const y = f.b0 * x + f.b1 * x1 + f.b2 * x2 - f.a1 * y1 - f.a2 * y2;
    x2 = x1;
    x1 = x;
    y2 = y1;
    y1 = y;
    out[i] = y;
  }
  return out;
}

/** Mean square of the K-weighted signal over its last `seconds`. */
function weightedPower(samples: Float32Array, sr: number, seconds: number): number {
  const [shelf, highpass] = kWeightingStages(sr);
  const weighted = runBiquad(runBiquad(samples, shelf), highpass);
  const count = Math.min(weighted.length, Math.max(1, Math.round(sr * seconds)));
  let sum = 0;
  for (let i = weighted.length - count; i < weighted.length; i++) sum += weighted[i] * weighted[i];
  return sum / count;
}

const toLufs = (power: number) => (power > 0 ? -0.691 + 10 * Math.log10(power) : -Infinity);

/** Summed channel power of the K-weighted last `seconds` of a stereo block. */
function blockPower(left: Float32Array, right: Float32Array, sr: number, seconds: number): number {
  return weightedPower(left, sr, seconds) + weightedPower(right, sr, seconds);
}

/**
 * Loudness (LUFS) of the last `seconds` of a stereo block. Earlier samples only
 * settle the filters, so pass a little more audio than the window.
 */
export function blockLoudness(left: Float32Array, right: Float32Array, sr: number, seconds = 0.4): number {
  return toLufs(blockPower(left, right, sr, seconds));
}

const ABSOLUTE_GATE = -70;
const RELATIVE_GATE = 10;
/** 3 s short-term window at one 400 ms block per 100 ms hop. */
const SHORT_TERM_BLOCKS = 30;
/** Integrated history cap: about three hours of 100 ms hops. */
const MAX_BLOCKS = 108_000;

/**
 * EBU R128 momentary, short-term and gated integrated loudness. Call `push`
 * once per hop (every ~100 ms) with the latest audio; each call measures one
 * 400 ms momentary block.
 */
export class LoudnessMeter {
  private blocks: number[] = [];

  push(left: Float32Array, right: Float32Array, sr: number) {
    this.blocks.push(blockPower(left, right, sr, 0.4));
    if (this.blocks.length > MAX_BLOCKS) this.blocks.splice(0, this.blocks.length - MAX_BLOCKS);
  }

  reset() {
    this.blocks = [];
  }

  get momentary(): number {
    return toLufs(this.blocks[this.blocks.length - 1] ?? 0);
  }

  get shortTerm(): number {
    const recent = this.blocks.slice(-SHORT_TERM_BLOCKS);
    return recent.length ? toLufs(recent.reduce((a, b) => a + b, 0) / recent.length) : -Infinity;
  }

  get integrated(): number {
    const audible = this.blocks.filter((p) => toLufs(p) > ABSOLUTE_GATE);
    if (!audible.length) return -Infinity;
    const gate = toLufs(audible.reduce((a, b) => a + b, 0) / audible.length) - RELATIVE_GATE;
    const kept = audible.filter((p) => toLufs(p) > gate);
    return kept.length ? toLufs(kept.reduce((a, b) => a + b, 0) / kept.length) : -Infinity;
  }
}

/**
 * Gated integrated loudness of a whole file (400 ms blocks, 100 ms hop, the
 * same gates as LoudnessMeter). Filters each channel once, so it is linear in
 * the file length.
 */
export function integratedLoudness(left: Float32Array, right: Float32Array, sr: number): number {
  const [shelf, highpass] = kWeightingStages(sr);
  const l = runBiquad(runBiquad(left, shelf), highpass);
  const r = runBiquad(runBiquad(right, shelf), highpass);
  const block = Math.max(1, Math.round(sr * 0.4));
  const hop = Math.max(1, Math.round(sr * 0.1));
  const n = Math.min(l.length, r.length);
  // Prefix sums of squares make each block O(1).
  const sums = new Float64Array(n + 1);
  for (let i = 0; i < n; i++) sums[i + 1] = sums[i] + l[i] * l[i] + r[i] * r[i];
  const powers: number[] = [];
  for (let end = Math.min(block, n); end <= n; end += hop) {
    const start = Math.max(0, end - block);
    powers.push((sums[end] - sums[start]) / (end - start));
    if (end === n) break;
  }
  const audible = powers.filter((p) => toLufs(p) > ABSOLUTE_GATE);
  if (!audible.length) return -Infinity;
  const gate = toLufs(audible.reduce((a, b) => a + b, 0) / audible.length) - RELATIVE_GATE;
  const kept = audible.filter((p) => toLufs(p) > gate);
  return kept.length ? toLufs(kept.reduce((a, b) => a + b, 0) / kept.length) : -Infinity;
}

/** Sample peak in dBFS. */
export function peakDb(samples: Float32Array): number {
  let peak = 0;
  for (let i = 0; i < samples.length; i++) peak = Math.max(peak, Math.abs(samples[i]));
  return peak > 0 ? 20 * Math.log10(peak) : -Infinity;
}

/** Pearson phase correlation, +1 mono-compatible to -1 out of phase; 0 for silence. */
export function correlation(left: Float32Array, right: Float32Array): number {
  let lr = 0;
  let ll = 0;
  let rr = 0;
  const n = Math.min(left.length, right.length);
  for (let i = 0; i < n; i++) {
    lr += left[i] * right[i];
    ll += left[i] * left[i];
    rr += right[i] * right[i];
  }
  return ll > 0 && rr > 0 ? lr / Math.sqrt(ll * rr) : 0;
}

/**
 * Magnitude spectrum of the latest samples in `bandCount` log-spaced bands
 * from 20 Hz to 20 kHz (or Nyquist). Each band holds its loudest bin, in dBFS
 * for a sine.
 */
export function spectrumDb(
  samples: Float32Array,
  sr: number,
  bandCount: number,
): { freqs: number[]; values: number[] } {
  let size = 1;
  while (size * 2 <= Math.min(samples.length, 8192)) size *= 2;
  const re = new Float64Array(size);
  const im = new Float64Array(size);
  const offset = samples.length - size;
  let windowSum = 0;
  for (let i = 0; i < size; i++) {
    const w = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / size);
    windowSum += w;
    re[i] = (samples[offset + i] ?? 0) * w;
  }
  if (size >= 2) fft(re, im);
  const bins = size / 2;
  const mag = new Float64Array(bins);
  for (let k = 0; k < bins; k++) mag[k] = (2 * Math.hypot(re[k], im[k])) / Math.max(1e-9, windowSum);

  const low = 20;
  const high = Math.min(20_000, sr / 2);
  const freqs: number[] = [];
  const values: number[] = [];
  const binHz = sr / Math.max(1, size);
  for (let b = 0; b < bandCount; b++) {
    const f0 = low * (high / low) ** (b / bandCount);
    const f1 = low * (high / low) ** ((b + 1) / bandCount);
    const k0 = Math.max(1, Math.floor(f0 / binHz));
    const k1 = Math.min(bins - 1, Math.max(k0, Math.ceil(f1 / binHz)));
    let best = 0;
    for (let k = k0; k <= k1; k++) best = Math.max(best, mag[k] ?? 0);
    freqs.push(Math.sqrt(f0 * f1));
    values.push(best > 0 ? 20 * Math.log10(best) : -Infinity);
  }
  return { freqs, values };
}
