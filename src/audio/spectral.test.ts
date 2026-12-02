import { describe, expect, it } from 'vitest';
import { spectralGain, spectrogram } from './clipDsp';

const SR = 44_100;

function tone(freq: number, n: number, amp: number) {
  return Float32Array.from({ length: n }, (_, i) => amp * Math.sin((2 * Math.PI * freq * i) / SR));
}

/** RMS of a pure-tone component via correlation with sin/cos. */
function toneLevel(data: Float32Array, freq: number, from: number, to: number): number {
  let s = 0;
  let c = 0;
  for (let i = from; i < to; i += 1) {
    const ph = (2 * Math.PI * freq * i) / SR;
    s += data[i] * Math.sin(ph);
    c += data[i] * Math.cos(ph);
  }
  return (2 * Math.hypot(s, c)) / (to - from);
}

describe('spectral editor DSP', () => {
  const n = 2 * SR;
  const low = tone(300, n, 0.3);
  const high = tone(3000, n, 0.3);
  const mix = low.map((v, i) => v + high[i]);

  it('removes only the selected band in the selected time range', () => {
    const out = spectralGain(
      { sampleRate: SR, channels: [mix] },
      { startSec: 0.5, endSec: 1.5, lowHz: 2000, highHz: 5000, gainDb: -60 },
    ).channels[0];
    const inside = [Math.round(0.7 * SR), Math.round(1.3 * SR)] as const;
    const outside = [Math.round(0.05 * SR), Math.round(0.35 * SR)] as const;
    // 3 kHz is gone inside the region…
    expect(toneLevel(out, 3000, ...inside)).toBeLessThan(0.003);
    // …untouched before it…
    expect(toneLevel(out, 3000, ...outside)).toBeGreaterThan(0.29);
    // …and the 300 Hz tone is untouched everywhere.
    expect(toneLevel(out, 300, ...inside)).toBeGreaterThan(0.29);
  });

  it('a 0 dB edit leaves the audio as it was', () => {
    const out = spectralGain(
      { sampleRate: SR, channels: [mix] },
      { startSec: 0, endSec: 2, lowHz: 20, highHz: 20000, gainDb: 0 },
    ).channels[0];
    let err = 0;
    for (let i = 0; i < n; i += 1) err = Math.max(err, Math.abs(out[i] - mix[i]));
    expect(err).toBeLessThan(1e-5);
  });

  it('draws a capped spectrogram with energy at the tone frequencies', () => {
    const spec = spectrogram({ sampleRate: SR, channels: [mix] }, 200);
    expect(spec.columns).toBe(200);
    expect(spec.rows).toBe(512);
    expect(spec.durationSec).toBeCloseTo(2, 3);
    const col = 100;
    const rowOf = (hz: number) => Math.round((hz / SR) * 1024);
    const at = (hz: number) => spec.data[col * spec.rows + rowOf(hz)];
    expect(at(300)).toBeGreaterThan(-20);
    expect(at(3000)).toBeGreaterThan(-20);
    expect(at(10000)).toBeLessThan(-60);
  });
});
