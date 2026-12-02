/**
 * On-device stem separation by DSP (no model, nothing uploaded).
 *
 * 1. STFT of every channel (2048-point Hann, hop 512).
 * 2. Harmonic/percussive separation on the summed magnitude: a median filter
 *    across time keeps sustained partials (harmonic), a median filter across
 *    frequency keeps broadband hits (percussive). Soft Wiener-style masks
 *    split each bin between the two.
 * 3. The percussive part is the **drums** stem. The harmonic part is split
 *    again: below a ~150 Hz crossover it is **bass**; in the voice band and
 *    panned to the centre (left and right agree) it is **vocals**; the rest is
 *    **other**.
 *
 * The four masks sum to one in every bin, so the stems add back up to the
 * original clip (up to floating-point rounding). Frames stream through a ring
 * buffer only as wide as the time median, so long clips do not need the whole
 * spectrogram in memory.
 *
 * This is the classic algorithmic approach; it separates well-mixed
 * electronic material reasonably and dense acoustic mixes less cleanly than a
 * trained model would. Mono clips have no stereo image, so their "vocals" stem
 * is only the harmonic voice band.
 */

import { fft, type ClipAudio } from './clipDsp';

export type StemName = 'drums' | 'bass' | 'vocals' | 'other';
export const STEM_NAMES: StemName[] = ['drums', 'bass', 'vocals', 'other'];
export type Stems = Record<StemName, ClipAudio>;

const SIZE = 2048;
const HOP = SIZE / 4;
const BINS = SIZE / 2 + 1;
/** Median widths: ~0.2 s across time, ~300 Hz across frequency at 44.1 kHz. */
const TIME_MEDIAN = 17;
const FREQ_MEDIAN = 17;

function hann(size: number): Float32Array {
  const w = new Float32Array(size);
  for (let i = 0; i < size; i += 1) w[i] = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / size);
  return w;
}

function median(values: Float32Array, scratch: Float32Array): number {
  scratch.set(values);
  scratch.sort();
  return scratch[scratch.length >> 1];
}

/** Raised-cosine step from 0 (below `lo` Hz) to 1 (above `hi` Hz). */
function rise(freq: number, lo: number, hi: number): number {
  if (freq <= lo) return 0;
  if (freq >= hi) return 1;
  return 0.5 - 0.5 * Math.cos((Math.PI * (freq - lo)) / (hi - lo));
}

export function separateStems(audio: ClipAudio): Stems {
  const channels = audio.channels.length ? audio.channels : [new Float32Array(0)];
  const len = channels[0].length;
  const sr = audio.sampleRate;
  const window = hann(SIZE);
  const frameCount = Math.ceil((len + SIZE) / HOP);
  const start = -SIZE;
  const stereo = channels.length >= 2;

  // Per-bin weights that depend only on frequency.
  const bassW = new Float32Array(BINS);
  const voiceBand = new Float32Array(BINS);
  for (let b = 0; b < BINS; b += 1) {
    const f = (b * sr) / SIZE;
    bassW[b] = 1 - rise(f, 110, 200);
    voiceBand[b] = rise(f, 180, 300) * (1 - rise(f, 7000, 10000));
  }

  const outputs = STEM_NAMES.map(() => channels.map(() => new Float64Array(len + 2 * SIZE)));
  const norm = new Float64Array(len + 2 * SIZE);

  // Ring buffer of analysed frames, centred on the frame being separated.
  const half = TIME_MEDIAN >> 1;
  type Frame = { re: Float64Array[]; im: Float64Array[]; mag: Float32Array; perc: Float32Array };
  const ring: (Frame | null)[] = new Array(TIME_MEDIAN).fill(null);
  const freqScratch = new Float32Array(FREQ_MEDIAN);
  const sortScratch = new Float32Array(FREQ_MEDIAN);
  const timeWindow = new Float32Array(TIME_MEDIAN);
  const timeScratch = new Float32Array(TIME_MEDIAN);

  const analyse = (f: number): Frame | null => {
    if (f < 0 || f >= frameCount) return null;
    const offset = start + f * HOP;
    const re: Float64Array[] = [];
    const im: Float64Array[] = [];
    const mag = new Float32Array(BINS);
    for (const data of channels) {
      const r = new Float64Array(SIZE);
      const i = new Float64Array(SIZE);
      for (let n = 0; n < SIZE; n += 1) {
        const idx = offset + n;
        r[n] = idx >= 0 && idx < len ? data[idx] * window[n] : 0;
      }
      fft(r, i);
      for (let b = 0; b < BINS; b += 1) mag[b] += Math.hypot(r[b], i[b]);
      re.push(r);
      im.push(i);
    }
    // Percussive estimate: median across neighbouring frequencies.
    const perc = new Float32Array(BINS);
    const hw = FREQ_MEDIAN >> 1;
    for (let b = 0; b < BINS; b += 1) {
      for (let k = 0; k < FREQ_MEDIAN; k += 1) {
        const j = Math.min(BINS - 1, Math.max(0, b - hw + k));
        freqScratch[k] = mag[j];
      }
      perc[b] = median(freqScratch, sortScratch);
    }
    return { re, im, mag, perc };
  };

  // Prime the ring with the frames after the first centre.
  for (let k = 0; k < TIME_MEDIAN; k += 1) ring[k] = analyse(k - half);

  const masks = STEM_NAMES.map(() => new Float32Array(BINS));
  for (let f = 0; f < frameCount; f += 1) {
    const centre = ring[half];
    if (centre) {
      for (let b = 0; b < BINS; b += 1) {
        // Harmonic estimate: median across neighbouring frames (missing
        // frames at the edges count as silence).
        for (let k = 0; k < TIME_MEDIAN; k += 1) timeWindow[k] = ring[k]?.mag[b] ?? 0;
        const harm = median(timeWindow, timeScratch);
        const perc = centre.perc[b];
        const h2 = harm * harm;
        const p2 = perc * perc;
        const total = h2 + p2;
        const mp = total > 1e-20 ? p2 / total : 0;
        const mh = 1 - mp;

        let centreness = 1;
        if (stereo) {
          const lr = centre.re[0][b];
          const li = centre.im[0][b];
          const rr = centre.re[1][b];
          const ri = centre.im[1][b];
          const energy = lr * lr + li * li + rr * rr + ri * ri;
          const sum = (lr + rr) ** 2 + (li + ri) ** 2;
          // 1 when left and right are identical, 0 when opposite or one-sided.
          const c = energy > 1e-20 ? Math.max(0, sum / (2 * energy) - 0.5) * 2 : 0;
          centreness = c * c;
        }
        const bass = mh * bassW[b];
        const vocals = mh * (1 - bassW[b]) * voiceBand[b] * centreness;
        masks[0][b] = mp;
        masks[1][b] = bass;
        masks[2][b] = vocals;
        masks[3][b] = Math.max(0, 1 - mp - bass - vocals);
      }

      const offset = f * HOP; // shifted by +SIZE relative to `start`
      for (let c = 0; c < channels.length; c += 1) {
        for (let s = 0; s < STEM_NAMES.length; s += 1) {
          const mask = masks[s];
          const re = new Float64Array(SIZE);
          const im = new Float64Array(SIZE);
          const srcRe = centre.re[c];
          const srcIm = centre.im[c];
          for (let b = 0; b < BINS; b += 1) {
            re[b] = srcRe[b] * mask[b];
            im[b] = srcIm[b] * mask[b];
            if (b > 0 && b < SIZE / 2) {
              re[SIZE - b] = re[b];
              im[SIZE - b] = -im[b];
            }
          }
          fft(re, im, true);
          const out = outputs[s][c];
          for (let n = 0; n < SIZE; n += 1) out[offset + n] += re[n] * window[n];
        }
      }
      for (let n = 0; n < SIZE; n += 1) norm[offset + n] += window[n] * window[n];
    }
    ring.shift();
    ring.push(analyse(f + half + 1));
  }

  const result = {} as Stems;
  STEM_NAMES.forEach((name, s) => {
    result[name] = {
      sampleRate: sr,
      channels: outputs[s].map((data) => {
        const lane = new Float32Array(len);
        for (let n = 0; n < len; n += 1) {
          const w = norm[n + SIZE];
          lane[n] = w > 1e-6 ? data[n + SIZE] / w : 0;
        }
        return lane;
      }),
    };
  });
  return result;
}
