import { describe, expect, it } from 'vitest';
import { separateStems, STEM_NAMES } from './stems';

const SR = 44_100;

function rms(data: Float32Array, from = 0, to = data.length): number {
  let acc = 0;
  for (let i = Math.floor(from); i < Math.floor(to); i += 1) acc += data[i] * data[i];
  return Math.sqrt(acc / Math.max(1, Math.floor(to) - Math.floor(from)));
}

/** A small mix: sustained bass at 55 Hz, a centred 440 Hz "voice", a hard-left
 * 2 kHz pad, and broadband clicks every quarter second. */
function mix(seconds = 2) {
  const n = Math.round(seconds * SR);
  const bass = new Float32Array(n);
  const voice = new Float32Array(n);
  const pad = new Float32Array(n);
  const clicks = new Float32Array(n);
  let seed = 7;
  for (let i = 0; i < n; i += 1) {
    bass[i] = 0.3 * Math.sin((2 * Math.PI * 55 * i) / SR);
    voice[i] = 0.2 * Math.sin((2 * Math.PI * 440 * i) / SR);
    pad[i] = 0.15 * Math.sin((2 * Math.PI * 2000 * i) / SR);
  }
  for (let start = 0; start < n; start += SR / 4) {
    for (let k = 0; k < 400 && start + k < n; k += 1) {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      clicks[start + k] = 0.6 * ((seed / 2 ** 32) * 2 - 1) * Math.exp(-k / 60);
    }
  }
  const left = new Float32Array(n);
  const right = new Float32Array(n);
  for (let i = 0; i < n; i += 1) {
    left[i] = bass[i] + voice[i] + pad[i] + clicks[i];
    right[i] = bass[i] + voice[i] + clicks[i];
  }
  return { left, right, bass, voice, pad, clicks };
}

describe('stem separation', () => {
  const src = mix();
  const stems = separateStems({ sampleRate: SR, channels: [src.left, src.right] });

  it('returns four stereo stems of the original length', () => {
    for (const name of STEM_NAMES) {
      expect(stems[name].channels).toHaveLength(2);
      expect(stems[name].channels[0].length).toBe(src.left.length);
    }
  });

  it('the stems add back up to the original', () => {
    for (let c = 0; c < 2; c += 1) {
      const original = c === 0 ? src.left : src.right;
      const sum = new Float32Array(original.length);
      for (const name of STEM_NAMES) stems[name].channels[c].forEach((v, i) => (sum[i] += v));
      const err = sum.map((v, i) => v - original[i]);
      expect(rms(err)).toBeLessThan(1e-4);
    }
  });

  it('puts the low sine in bass, the clicks in drums and the centred tone in vocals', () => {
    const mid = (data: Float32Array) => rms(data, SR * 0.25, SR * 1.75);
    // Bass stem carries most of the 55 Hz energy and little of anything else.
    expect(mid(stems.bass.channels[1])).toBeGreaterThan(0.15);
    // Drums are much louder around a click than between clicks.
    const d = stems.drums.channels[1];
    expect(rms(d, SR * 0.5, SR * 0.5 + 300)).toBeGreaterThan(4 * rms(d, SR * 0.6, SR * 0.7));
    // The centred 440 Hz tone lands in vocals; the hard-left pad does not.
    expect(mid(stems.vocals.channels[1])).toBeGreaterThan(0.08);
    expect(mid(stems.other.channels[0])).toBeGreaterThan(0.05); // the left-only pad
    expect(mid(stems.other.channels[1])).toBeLessThan(mid(stems.other.channels[0]));
  });

  it('handles silence and very short clips', () => {
    const silent = separateStems({ sampleRate: SR, channels: [new Float32Array(1000)] });
    for (const name of STEM_NAMES) expect(rms(silent[name].channels[0])).toBe(0);
    const empty = separateStems({ sampleRate: SR, channels: [new Float32Array(0)] });
    expect(empty.drums.channels[0].length).toBe(0);
  });
});
