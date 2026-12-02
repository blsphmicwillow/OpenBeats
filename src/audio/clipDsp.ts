/**
 * Offline DSP for destructive audio-clip edits.
 *
 * Everything here works on plain Float32Array channels, so it runs the same in
 * the browser, in the desktop WebView and in unit tests. Results are rendered
 * into new media (see `processAudioClip` in the store), which means Web Audio
 * playback and the native Rust engine play exactly the same processed audio.
 *
 * The algorithms are standard, written from scratch for OpenBeats:
 * - time stretch: WSOLA (waveform-similarity overlap-add), pitch preserved;
 * - pitch shift: WSOLA stretch followed by cubic resampling, length preserved;
 * - noise reduction: STFT spectral gate against a noise profile learned from
 *   the quietest frames of the clip;
 * - amplify, polarity invert and DC-offset removal.
 */

export interface ClipAudio {
  sampleRate: number;
  /** One array per channel, all the same length. */
  channels: Float32Array[];
}

export const MIN_STRETCH = 0.25;
export const MAX_STRETCH = 4;
export const MAX_PITCH_CENTS = 2400;
export const NO_NOISE_PROFILE =
  'the clip has no quiet section to learn the noise from — it needs a pause or a lead-in';

function frames(audio: ClipAudio): number {
  return audio.channels[0]?.length ?? 0;
}

function mapChannels(audio: ClipAudio, fn: (data: Float32Array) => Float32Array): ClipAudio {
  return { sampleRate: audio.sampleRate, channels: audio.channels.map(fn) };
}

/** Multiplies every sample by a gain in decibels. */
export function amplify(audio: ClipAudio, db: number): ClipAudio {
  const gain = 10 ** (db / 20);
  return mapChannels(audio, (data) => data.map((s) => s * gain));
}

/** Flips the polarity of every channel. */
export function invertPolarity(audio: ClipAudio): ClipAudio {
  return mapChannels(audio, (data) => data.map((s) => -s));
}

/** Removes a constant offset from each channel (its mean). */
export function removeDcOffset(audio: ClipAudio): ClipAudio {
  return mapChannels(audio, (data) => {
    if (!data.length) return data.slice();
    let sum = 0;
    for (let i = 0; i < data.length; i += 1) sum += data[i];
    const mean = sum / data.length;
    return data.map((s) => s - mean);
  });
}

/** Periodic Hann window: overlapping copies at hop N/2 or N/4 sum to a constant. */
function hann(size: number): Float32Array {
  const w = new Float32Array(size);
  for (let i = 0; i < size; i += 1) w[i] = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / size);
  return w;
}

/**
 * Changes duration without changing pitch. `ratio` is output length divided by
 * input length: 2 plays twice as long, 0.5 twice as fast.
 */
export function timeStretch(audio: ClipAudio, ratio: number): ClipAudio {
  const r = Math.min(MAX_STRETCH, Math.max(MIN_STRETCH, ratio));
  const inLen = frames(audio);
  if (!inLen || Math.abs(r - 1) < 1e-6) {
    return mapChannels(audio, (d) => d.slice());
  }
  const sr = audio.sampleRate;
  // ~40 ms frames, 50% overlap, ~10 ms similarity search either side.
  const size = Math.max(64, 2 * Math.round((0.04 * sr) / 2));
  const synthHop = size / 2;
  const analysisHop = synthHop / r;
  const tolerance = Math.max(8, Math.round(0.01 * sr));
  const outLen = Math.max(1, Math.round(inLen * r));
  const window = hann(size);

  // Similarity is judged on a mono mix so stereo channels share one splice
  // point and keep their phase relationship.
  const mono = new Float32Array(inLen);
  for (const ch of audio.channels) for (let i = 0; i < inLen; i += 1) mono[i] += ch[i];
  const sampleAt = (data: Float32Array, i: number) => (i >= 0 && i < data.length ? data[i] : 0);

  const correlate = (a: number, b: number, stride: number): number => {
    let acc = 0;
    for (let i = 0; i < size; i += stride) acc += sampleAt(mono, a + i) * sampleAt(mono, b + i);
    return acc;
  };

  const out = audio.channels.map(() => new Float32Array(outLen + size));
  const norm = new Float32Array(outLen + size);
  let prevPos = 0;
  const frameCount = Math.ceil(outLen / synthHop) + 1;

  for (let k = 0; k < frameCount; k += 1) {
    const outPos = k * synthHop;
    const nominal = Math.round(k * analysisHop);
    let pos = nominal;
    if (k > 0) {
      // The ideal next frame continues the previous one naturally.
      const target = prevPos + synthHop;
      const lo = Math.max(0, nominal - tolerance);
      const hi = Math.min(inLen - 1, nominal + tolerance);
      let best = -Infinity;
      // Coarse search, then refine around the winner.
      for (let p = lo; p <= hi; p += 4) {
        const score = correlate(target, p, 8);
        if (score > best) {
          best = score;
          pos = p;
        }
      }
      const coarse = pos;
      let fine = -Infinity;
      for (let p = Math.max(lo, coarse - 4); p <= Math.min(hi, coarse + 4); p += 1) {
        const score = correlate(target, p, 2);
        if (score > fine) {
          fine = score;
          pos = p;
        }
      }
    }
    prevPos = pos;
    for (let i = 0; i < size; i += 1) {
      const o = outPos + i;
      if (o >= norm.length) break;
      const w = window[i];
      norm[o] += w;
      for (let c = 0; c < out.length; c += 1) out[c][o] += w * sampleAt(audio.channels[c], pos + i);
    }
  }

  const channels = out.map((data) => {
    const result = new Float32Array(outLen);
    for (let i = 0; i < outLen; i += 1) result[i] = norm[i] > 1e-3 ? data[i] / norm[i] : 0;
    return result;
  });
  return { sampleRate: sr, channels };
}

/** Cubic (Catmull-Rom) resampling to a new length. */
export function resampleToLength(data: Float32Array, length: number): Float32Array {
  const out = new Float32Array(Math.max(0, length));
  if (!data.length || !length) return out;
  const step = data.length / length;
  const at = (i: number) => data[Math.min(data.length - 1, Math.max(0, i))];
  for (let n = 0; n < length; n += 1) {
    const x = n * step;
    const i = Math.floor(x);
    const t = x - i;
    const p0 = at(i - 1);
    const p1 = at(i);
    const p2 = at(i + 1);
    const p3 = at(i + 2);
    out[n] =
      p1 +
      0.5 * t * (p2 - p0 + t * (2 * p0 - 5 * p1 + 4 * p2 - p3 + t * (3 * (p1 - p2) + p3 - p0)));
  }
  return out;
}

/** Shifts pitch by `cents` while keeping the clip's duration. */
export function pitchShift(audio: ClipAudio, cents: number): ClipAudio {
  const c = Math.min(MAX_PITCH_CENTS, Math.max(-MAX_PITCH_CENTS, cents));
  if (Math.abs(c) < 0.5 || !frames(audio)) return mapChannels(audio, (d) => d.slice());
  const factor = 2 ** (c / 1200);
  const stretched = timeStretch(audio, factor);
  const length = frames(audio);
  return mapChannels(stretched, (d) => resampleToLength(d, length));
}

/** In-place iterative radix-2 FFT. `inverse` scales by 1/n. */
export function fft(re: Float64Array, im: Float64Array, inverse = false): void {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i += 1) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) {
      [re[i], re[j]] = [re[j], re[i]];
      [im[i], im[j]] = [im[j], im[i]];
    }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const angle = ((inverse ? 2 : -2) * Math.PI) / len;
    const wr = Math.cos(angle);
    const wi = Math.sin(angle);
    for (let i = 0; i < n; i += len) {
      let cr = 1;
      let ci = 0;
      for (let j = 0; j < len / 2; j += 1) {
        const a = i + j;
        const b = a + len / 2;
        const tr = re[b] * cr - im[b] * ci;
        const ti = re[b] * ci + im[b] * cr;
        re[b] = re[a] - tr;
        im[b] = im[a] - ti;
        re[a] += tr;
        im[a] += ti;
        const next = cr * wr - ci * wi;
        ci = cr * wi + ci * wr;
        cr = next;
      }
    }
  }
  if (inverse) {
    for (let i = 0; i < n; i += 1) {
      re[i] /= n;
      im[i] /= n;
    }
  }
}

export interface NoiseReductionOptions {
  /** How far gated bins are pulled down, in dB. */
  reductionDb?: number;
  /** How far above the noise floor a bin must be to pass, in dB. */
  sensitivityDb?: number;
  /** Share of the quietest frames used as the noise profile (0..1). */
  profileShare?: number;
}

/**
 * Spectral-gate noise reduction. The noise profile is the average magnitude
 * spectrum of the quietest frames, so hiss and hum under a performance are
 * learned from the clip's own pauses.
 */
export function reduceNoise(audio: ClipAudio, options: NoiseReductionOptions = {}): ClipAudio {
  const reductionDb = Math.max(0, options.reductionDb ?? 18);
  const sensitivityDb = options.sensitivityDb ?? 6;
  const share = Math.min(1, Math.max(0.01, options.profileShare ?? 0.1));
  const len = frames(audio);
  const size = 2048;
  const hop = size / 4;
  if (len < size) return mapChannels(audio, (d) => d.slice());

  const window = hann(size);
  const bins = size / 2 + 1;
  const frameCount = Math.ceil((len + size) / hop);
  const start = -size; // pad so the edges get full overlap
  const floor = 10 ** (-reductionDb / 20);
  const threshold = 10 ** (sensitivityDb / 20);

  const analyse = (data: Float32Array) => {
    const mags: Float32Array[] = [];
    const spectra: { re: Float64Array; im: Float64Array }[] = [];
    for (let f = 0; f < frameCount; f += 1) {
      const re = new Float64Array(size);
      const im = new Float64Array(size);
      const offset = start + f * hop;
      for (let i = 0; i < size; i += 1) {
        const idx = offset + i;
        re[i] = idx >= 0 && idx < len ? data[idx] * window[i] : 0;
      }
      fft(re, im);
      const mag = new Float32Array(bins);
      for (let b = 0; b < bins; b += 1) mag[b] = Math.hypot(re[b], im[b]);
      mags.push(mag);
      spectra.push({ re, im });
    }
    return { mags, spectra };
  };

  const perChannel = audio.channels.map(analyse);

  // Frame energy over all channels picks the quietest frames for the profile.
  // Only frames lying fully inside the clip qualify: the zero-padded edge
  // frames are artificially quiet and would drag the profile too low.
  const energies = Array.from({ length: frameCount }, (_, f) => {
    let e = 0;
    for (const ch of perChannel) for (let b = 0; b < bins; b += 1) e += ch.mags[f][b] ** 2;
    const offset = start + f * hop;
    return { f, e, inside: offset >= 0 && offset + size <= len };
  });
  const usable = energies.filter(({ e, inside }) => inside && e > 0);
  const pool = usable.length ? usable : energies;
  pool.sort((a, b) => a.e - b.e);
  const quiet = pool.slice(0, Math.max(1, Math.floor(pool.length * share)));
  // Without a distinct quiet section the "noise profile" would be the music
  // itself and the whole clip would be gated away. Require the quiet frames to
  // sit at least 10 dB under the clip's typical level.
  const median = pool[Math.floor(pool.length / 2)].e;
  const quietMean = quiet.reduce((acc, { e }) => acc + e, 0) / quiet.length;
  if (!(quietMean * 10 < median)) {
    throw new Error(NO_NOISE_PROFILE);
  }

  const channels = perChannel.map(({ mags, spectra }) => {
    const profile = new Float32Array(bins);
    for (const { f } of quiet) for (let b = 0; b < bins; b += 1) profile[b] += mags[f][b];
    for (let b = 0; b < bins; b += 1) profile[b] = (profile[b] / quiet.length) * threshold;

    const out = new Float64Array(len + 2 * size);
    const norm = new Float64Array(len + 2 * size);
    let prevGain = new Float32Array(bins).fill(1);
    const raw = new Float32Array(bins);
    for (let f = 0; f < frameCount; f += 1) {
      const mag = mags[f];
      for (let b = 0; b < bins; b += 1) raw[b] = mag[b] > profile[b] ? 1 : floor;
      // Smooth across neighbouring bins, then let gates open fast and close
      // slowly so tails are not chopped (fewer "musical noise" artefacts).
      const gain = new Float32Array(bins);
      for (let b = 0; b < bins; b += 1) {
        let acc = 0;
        let n = 0;
        for (let d = -2; d <= 2; d += 1) {
          const j = b + d;
          if (j >= 0 && j < bins) {
            acc += raw[j];
            n += 1;
          }
        }
        const target = acc / n;
        gain[b] = target >= prevGain[b] ? target : prevGain[b] + (target - prevGain[b]) * 0.5;
      }
      prevGain = gain;

      const { re, im } = spectra[f];
      for (let b = 0; b < bins; b += 1) {
        re[b] *= gain[b];
        im[b] *= gain[b];
        if (b > 0 && b < size / 2) {
          re[size - b] = re[b];
          im[size - b] = -im[b];
        }
      }
      fft(re, im, true);
      const offset = f * hop; // shifted by +size relative to `start`
      for (let i = 0; i < size; i += 1) {
        out[offset + i] += re[i] * window[i];
        norm[offset + i] += window[i] * window[i];
      }
    }
    const result = new Float32Array(len);
    for (let i = 0; i < len; i += 1) {
      const n = norm[i + size];
      result[i] = n > 1e-6 ? out[i + size] / n : 0;
    }
    return result;
  });
  return { sampleRate: audio.sampleRate, channels };
}

export interface SpectralRegion {
  /** Time range in seconds from the start of the clip's source audio. */
  startSec: number;
  endSec: number;
  /** Frequency range in Hz. */
  lowHz: number;
  highHz: number;
  /** Gain applied inside the region, in dB (negative removes). */
  gainDb: number;
}

/**
 * Spectral edit: scales the STFT bins inside a time × frequency rectangle by
 * `gainDb`, with raised-cosine edges (~25 ms in time, ~1/6 octave in
 * frequency) so the cut does not ring or click.
 */
export function spectralGain(audio: ClipAudio, region: SpectralRegion): ClipAudio {
  const len = frames(audio);
  const size = 2048;
  const hop = size / 4;
  if (!len) return mapChannels(audio, (d) => d.slice());
  const sr = audio.sampleRate;
  const lowHz = Math.max(0, Math.min(region.lowHz, region.highHz));
  const highHz = Math.max(region.lowHz, region.highHz);
  const t0 = Math.min(region.startSec, region.endSec);
  const t1 = Math.max(region.startSec, region.endSec);
  const target = 10 ** (region.gainDb / 20);
  const window = hann(size);
  const bins = size / 2 + 1;
  const frameCount = Math.ceil((len + size) / hop);
  const start = -size;
  const fadeSec = 0.025;
  const octaveFade = 1 / 6;

  const smooth = (x: number) => 0.5 - 0.5 * Math.cos(Math.PI * Math.min(1, Math.max(0, x)));
  // 1 fully inside the rectangle, 0 outside, smooth across the edges.
  const timeWeight = (sec: number) =>
    smooth((sec - (t0 - fadeSec)) / fadeSec) * smooth(((t1 + fadeSec) - sec) / fadeSec);
  const freqWeight = new Float32Array(bins);
  for (let b = 0; b < bins; b += 1) {
    const f = Math.max(1, (b * sr) / size);
    const below = Math.log2(f / Math.max(1, lowHz));
    const above = Math.log2(Math.max(1, highHz) / f);
    const lowEdge = lowHz <= 0 ? 1 : smooth((below + octaveFade) / octaveFade);
    freqWeight[b] = lowEdge * smooth((above + octaveFade) / octaveFade);
  }

  const channels = audio.channels.map((data) => {
    const out = new Float64Array(len + 2 * size);
    const norm = new Float64Array(len + 2 * size);
    for (let f = 0; f < frameCount; f += 1) {
      const offset = start + f * hop;
      const centreSec = (offset + size / 2) / sr;
      const tw = timeWeight(centreSec);
      const re = new Float64Array(size);
      const im = new Float64Array(size);
      for (let i = 0; i < size; i += 1) {
        const idx = offset + i;
        re[i] = idx >= 0 && idx < len ? data[idx] * window[i] : 0;
      }
      if (tw > 0) {
        fft(re, im);
        for (let b = 0; b < bins; b += 1) {
          const w = tw * freqWeight[b];
          const g = 1 + (target - 1) * w;
          re[b] *= g;
          im[b] *= g;
          if (b > 0 && b < size / 2) {
            re[size - b] = re[b];
            im[size - b] = -im[b];
          }
        }
        fft(re, im, true);
      }
      for (let i = 0; i < size; i += 1) {
        out[f * hop + i] += re[i] * window[i];
        norm[f * hop + i] += window[i] * window[i];
      }
    }
    const result = new Float32Array(len);
    for (let i = 0; i < len; i += 1) {
      const n = norm[i + size];
      result[i] = n > 1e-6 ? out[i + size] / n : 0;
    }
    return result;
  });
  return { sampleRate: sr, channels };
}

export interface Spectrogram {
  /** Time columns. */
  columns: number;
  /** Linear frequency rows, 0 Hz to Nyquist. */
  rows: number;
  /** Magnitudes in dBFS, column-major: `data[column * rows + row]`. */
  data: Float32Array;
  sampleRate: number;
  durationSec: number;
}

/** Display spectrogram of the channel mix, capped at `maxColumns` columns. */
export function spectrogram(audio: ClipAudio, maxColumns = 1200): Spectrogram {
  const len = frames(audio);
  const size = 1024;
  const rows = size / 2;
  const sr = audio.sampleRate;
  const columns = Math.max(1, Math.min(maxColumns, Math.ceil(len / 256)));
  const data = new Float32Array(columns * rows).fill(-120);
  const window = hann(size);
  const re = new Float64Array(size);
  const im = new Float64Array(size);
  const gain = 2 / (size * 0.5 * Math.max(1, audio.channels.length)); // Hann coherent gain, channel average
  for (let c = 0; c < columns; c += 1) {
    const centre = Math.round(((c + 0.5) / columns) * len);
    const offset = centre - size / 2;
    for (let i = 0; i < size; i += 1) {
      const idx = offset + i;
      let v = 0;
      if (idx >= 0 && idx < len) for (const ch of audio.channels) v += ch[idx];
      re[i] = v * window[i];
      im[i] = 0;
    }
    fft(re, im);
    for (let r = 0; r < rows; r += 1) {
      const mag = Math.hypot(re[r], im[r]) * gain;
      data[c * rows + r] = mag > 1e-6 ? 20 * Math.log10(mag) : -120;
    }
  }
  return { columns, rows, data, sampleRate: sr, durationSec: len / sr };
}

export type ClipProcess =
  | { kind: 'spectral'; region: SpectralRegion }
  | { kind: 'stretch'; ratio: number }
  | { kind: 'pitch'; cents: number }
  | { kind: 'denoise'; reductionDb?: number; sensitivityDb?: number }
  | { kind: 'amplify'; db: number }
  | { kind: 'invert' }
  | { kind: 'dc' };

export function applyClipProcess(audio: ClipAudio, process: ClipProcess): ClipAudio {
  switch (process.kind) {
    case 'spectral':
      return spectralGain(audio, process.region);
    case 'stretch':
      return timeStretch(audio, process.ratio);
    case 'pitch':
      return pitchShift(audio, process.cents);
    case 'denoise':
      return reduceNoise(audio, process);
    case 'amplify':
      return amplify(audio, process.db);
    case 'invert':
      return invertPolarity(audio);
    case 'dc':
      return removeDcOffset(audio);
  }
}

/** 32-bit float WAV, so repeated edits never accumulate 16-bit quantisation. */
export function encodeFloatWav(audio: ClipAudio): ArrayBuffer {
  const numCh = Math.max(1, audio.channels.length);
  const len = frames(audio);
  const dataBytes = len * numCh * 4;
  const view = new DataView(new ArrayBuffer(44 + dataBytes));
  const text = (offset: number, s: string) => {
    for (let i = 0; i < s.length; i += 1) view.setUint8(offset + i, s.charCodeAt(i));
  };
  text(0, 'RIFF');
  view.setUint32(4, 36 + dataBytes, true);
  text(8, 'WAVE');
  text(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 3, true); // IEEE float
  view.setUint16(22, numCh, true);
  view.setUint32(24, audio.sampleRate, true);
  view.setUint32(28, audio.sampleRate * numCh * 4, true);
  view.setUint16(32, numCh * 4, true);
  view.setUint16(34, 32, true);
  text(36, 'data');
  view.setUint32(40, dataBytes, true);
  let offset = 44;
  for (let i = 0; i < len; i += 1) {
    for (let c = 0; c < numCh; c += 1) {
      const s = audio.channels[c]?.[i] ?? 0;
      view.setFloat32(offset, Number.isFinite(s) ? s : 0, true);
      offset += 4;
    }
  }
  return view.buffer;
}
