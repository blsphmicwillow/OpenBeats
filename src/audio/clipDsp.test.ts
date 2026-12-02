import { describe, expect, it } from 'vitest';
import {
  amplify,
  applyClipProcess,
  encodeFloatWav,
  fft,
  invertPolarity,
  pitchShift,
  reduceNoise,
  removeDcOffset,
  resampleToLength,
  timeStretch,
  type ClipAudio,
} from './clipDsp';

const SR = 44_100;

function sine(freq: number, seconds: number, amp = 0.5, sr = SR): Float32Array {
  const out = new Float32Array(Math.round(seconds * sr));
  for (let i = 0; i < out.length; i += 1) out[i] = amp * Math.sin((2 * Math.PI * freq * i) / sr);
  return out;
}

/** Deterministic white noise. */
function noise(length: number, amp: number, seed = 1): Float32Array {
  let s = seed;
  const out = new Float32Array(length);
  for (let i = 0; i < length; i += 1) {
    s = (s * 1664525 + 1013904223) >>> 0;
    out[i] = amp * ((s / 2 ** 32) * 2 - 1);
  }
  return out;
}

/** Frequency estimate from positive-going zero crossings in the middle half. */
function estimateFreq(data: Float32Array, sr = SR): number {
  const from = Math.floor(data.length / 4);
  const to = Math.floor((3 * data.length) / 4);
  let first = -1;
  let last = -1;
  let count = 0;
  for (let i = from + 1; i < to; i += 1) {
    if (data[i - 1] < 0 && data[i] >= 0) {
      if (first < 0) first = i;
      last = i;
      count += 1;
    }
  }
  return ((count - 1) * sr) / (last - first);
}

function rms(data: Float32Array, start = 0, end = data.length): number {
  const from = Math.floor(start);
  const to = Math.floor(end);
  let acc = 0;
  for (let i = from; i < to; i += 1) acc += data[i] * data[i];
  return Math.sqrt(acc / Math.max(1, to - from));
}

const mono = (data: Float32Array): ClipAudio => ({ sampleRate: SR, channels: [data] });

describe('clip DSP', () => {
  it('amplify, invert and DC removal do what they say', () => {
    const input = mono(Float32Array.from([0.1, 0.2, 0.3]));
    expect(Array.from(amplify(input, 20 * Math.log10(2)).channels[0])).toEqual(
      [0.2, 0.4, 0.6].map((v) => expect.closeTo(v, 5)),
    );
    expect(Array.from(invertPolarity(input).channels[0])).toEqual(
      [-0.1, -0.2, -0.3].map((v) => expect.closeTo(v, 6)),
    );
    const dc = removeDcOffset(input).channels[0];
    expect(dc.reduce((a, b) => a + b, 0)).toBeCloseTo(0, 6);
    // The input is never mutated.
    expect(input.channels[0][0]).toBeCloseTo(0.1, 6);
  });

  it('FFT round-trips', () => {
    const re = Float64Array.from({ length: 64 }, (_, i) => Math.sin(i) + 0.3 * Math.cos(3 * i));
    const original = re.slice();
    const im = new Float64Array(64);
    fft(re, im);
    fft(re, im, true);
    for (let i = 0; i < 64; i += 1) expect(re[i]).toBeCloseTo(original[i], 9);
  });

  it('time stretch changes length but keeps pitch', () => {
    const input = mono(sine(440, 1));
    for (const ratio of [0.5, 1.5, 2]) {
      const out = timeStretch(input, ratio).channels[0];
      expect(out.length).toBe(Math.round(input.channels[0].length * ratio));
      expect(estimateFreq(out)).toBeCloseTo(440, -1); // within ±5 Hz
      // No dropouts or blow-ups: level stays near the input's.
      expect(rms(out, out.length / 4, (3 * out.length) / 4)).toBeGreaterThan(0.3);
      expect(rms(out, out.length / 4, (3 * out.length) / 4)).toBeLessThan(0.42);
    }
  });

  it('stereo channels stay the same length and in phase', () => {
    const left = sine(220, 0.5);
    const out = timeStretch({ sampleRate: SR, channels: [left, left.slice()] }, 1.3);
    expect(out.channels[0].length).toBe(out.channels[1].length);
    expect(Array.from(out.channels[0].slice(1000, 1100))).toEqual(Array.from(out.channels[1].slice(1000, 1100)));
  });

  it('pitch shift moves pitch but keeps length', () => {
    const input = mono(sine(300, 1));
    const up = pitchShift(input, 1200).channels[0];
    expect(up.length).toBe(input.channels[0].length);
    expect(estimateFreq(up)).toBeGreaterThan(590);
    expect(estimateFreq(up)).toBeLessThan(610);
    const down = pitchShift(input, -700).channels[0];
    expect(estimateFreq(down)).toBeCloseTo(300 * 2 ** (-7 / 12), -1);
  });

  it('resampling keeps a slow signal intact', () => {
    const input = sine(100, 0.1);
    const out = resampleToLength(input, input.length * 2);
    expect(out.length).toBe(input.length * 2);
    expect(estimateFreq(out, SR * 2)).toBeCloseTo(100, 0);
  });

  it('noise reduction learns the floor from pauses and keeps the tone', () => {
    const second = SR;
    const signal = new Float32Array(2 * second);
    const tone = sine(1000, 1, 0.4);
    signal.set(tone, second); // first second is noise only
    const hiss = noise(signal.length, 0.02);
    for (let i = 0; i < signal.length; i += 1) signal[i] += hiss[i];

    const out = reduceNoise(mono(signal), { reductionDb: 24 }).channels[0];
    expect(out.length).toBe(signal.length);
    const before = rms(signal, 4096, second - 4096);
    const after = rms(out, 4096, second - 4096);
    expect(after).toBeLessThan(before / 4); // at least ~12 dB quieter in the pause
    const toneBefore = rms(signal, second + 4096, 2 * second - 4096);
    const toneAfter = rms(out, second + 4096, 2 * second - 4096);
    expect(toneAfter / toneBefore).toBeGreaterThan(0.9);
    expect(estimateFreq(out.slice(second))).toBeCloseTo(1000, -1);
  });

  it('noise reduction refuses a clip with no quiet section instead of gating the music', () => {
    const steady = mono(sine(440, 1, 0.4));
    expect(() => reduceNoise(steady)).toThrow(/no quiet section/);
  });

  it('dispatches processes and writes a valid float WAV', () => {
    const audio = { sampleRate: 22_050, channels: [Float32Array.from([0, 0.5, -0.5]), Float32Array.from([1, 0, -1])] };
    const flipped = applyClipProcess(audio, { kind: 'invert' });
    expect(flipped.channels[0][1]).toBeCloseTo(-0.5, 6);

    const wav = new DataView(encodeFloatWav(audio));
    const tag = (o: number) => String.fromCharCode(...[0, 1, 2, 3].map((i) => wav.getUint8(o + i)));
    expect(tag(0)).toBe('RIFF');
    expect(tag(8)).toBe('WAVE');
    expect(wav.getUint16(20, true)).toBe(3);
    expect(wav.getUint16(22, true)).toBe(2);
    expect(wav.getUint32(24, true)).toBe(22_050);
    expect(wav.getUint32(40, true)).toBe(3 * 2 * 4);
    // Interleaved L/R frames.
    expect(wav.getFloat32(44 + 8, true)).toBeCloseTo(0.5, 6);
    expect(wav.getFloat32(44 + 12, true)).toBeCloseTo(0, 6);
    expect(wav.getFloat32(44 + 20, true)).toBeCloseTo(-1, 6);
  });
});
