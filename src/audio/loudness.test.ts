import { describe, expect, it } from 'vitest';
import { blockLoudness, correlation, integratedLoudness, LoudnessMeter, peakDb, spectrumDb } from './loudness';

function sine(freq: number, dbfs: number, sr: number, seconds: number, phase = 0): Float32Array {
  const amp = 10 ** (dbfs / 20);
  const out = new Float32Array(Math.round(sr * seconds));
  for (let i = 0; i < out.length; i++) out[i] = amp * Math.sin((2 * Math.PI * freq * i) / sr + phase);
  return out;
}

describe('blockLoudness (ITU-R BS.1770)', () => {
  it('reads a stereo 1 kHz sine at -23 dBFS as -23 LUFS at 48 kHz and 44.1 kHz', () => {
    for (const sr of [48_000, 44_100]) {
      const tone = sine(1000, -23, sr, 0.6);
      expect(blockLoudness(tone, tone, sr, 0.4)).toBeCloseTo(-23, 0);
    }
  });

  it('weights lows down and is -Infinity for silence', () => {
    const sr = 48_000;
    const low = sine(30, -23, sr, 1);
    expect(blockLoudness(low, low, sr, 0.4)).toBeLessThan(-24);
    const silent = new Float32Array(sr);
    expect(blockLoudness(silent, silent, sr, 0.4)).toBe(-Infinity);
  });
});

describe('LoudnessMeter', () => {
  const sr = 48_000;
  const tone = sine(1000, -23, sr, 0.6);
  const quiet = sine(1000, -50, sr, 0.6);
  const silent = new Float32Array(tone.length);

  it('gates silence and quiet passages out of the integrated value', () => {
    const meter = new LoudnessMeter();
    for (let i = 0; i < 10; i++) meter.push(tone, tone, sr);
    for (let i = 0; i < 10; i++) meter.push(silent, silent, sr);
    for (let i = 0; i < 10; i++) meter.push(quiet, quiet, sr);
    expect(meter.integrated).toBeCloseTo(-23, 0);
    expect(meter.momentary).toBeCloseTo(-50, 0);
  });

  it('averages short-term over the last 3 s and resets', () => {
    const meter = new LoudnessMeter();
    for (let i = 0; i < 40; i++) meter.push(tone, tone, sr);
    expect(meter.shortTerm).toBeCloseTo(-23, 0);
    meter.reset();
    expect(meter.integrated).toBe(-Infinity);
    expect(meter.shortTerm).toBe(-Infinity);
  });
});

describe('meters', () => {
  it('reports the sample peak in dBFS', () => {
    expect(peakDb(sine(440, -6, 48_000, 0.1))).toBeCloseTo(-6, 1);
    expect(peakDb(new Float32Array(8))).toBe(-Infinity);
  });

  it('measures phase correlation', () => {
    const a = sine(220, -12, 48_000, 0.2);
    expect(correlation(a, a)).toBeCloseTo(1, 3);
    expect(correlation(a, a.map((v) => -v))).toBeCloseTo(-1, 3);
    expect(correlation(a, sine(220, -12, 48_000, 0.2, Math.PI / 2))).toBeCloseTo(0, 1);
  });

  it('puts a tone in the matching log-frequency band', () => {
    const bands = spectrumDb(sine(1000, -12, 48_000, 0.2), 48_000, 64);
    const loudest = bands.values.indexOf(Math.max(...bands.values));
    expect(bands.freqs[loudest]).toBeGreaterThan(800);
    expect(bands.freqs[loudest]).toBeLessThan(1250);
    expect(bands.values[loudest]).toBeGreaterThan(-20);
  });
});

describe('decodeScopeBytes', () => {
  it('splits the native payload into rate and channels', async () => {
    const { decodeScopeBytes } = await import('./masterScope');
    const buf = new ArrayBuffer(4 + 2 * 8);
    const view = new DataView(buf);
    view.setFloat32(0, 44_100, true);
    [0.5, -0.5, 0.25, -0.25].forEach((v, i) => view.setFloat32(4 + i * 4, v, true));
    const block = decodeScopeBytes(buf)!;
    expect(block.sampleRate).toBe(44_100);
    expect([...block.left]).toEqual([0.5, 0.25]);
    expect([...block.right]).toEqual([-0.5, -0.25]);
    expect(decodeScopeBytes(new ArrayBuffer(4))).toBeNull();
  });
});

describe('integratedLoudness', () => {
  it('reads a whole stereo -18 dBFS tone as -18 LUFS and silence as -Infinity', () => {
    const tone = sine(1000, -18, 48_000, 5);
    expect(integratedLoudness(tone, tone, 48_000)).toBeCloseTo(-18, 0);
    const silent = new Float32Array(48_000);
    expect(integratedLoudness(silent, silent, 48_000)).toBe(-Infinity);
  });

  it('gates out a long quiet intro', () => {
    const sr = 44_100;
    const quiet = sine(1000, -50, sr, 10);
    const loud = sine(1000, -14, sr, 5);
    const both = new Float32Array(quiet.length + loud.length);
    both.set(quiet);
    both.set(loud, quiet.length);
    expect(integratedLoudness(both, both, sr)).toBeCloseTo(-14, 0);
  });
});
