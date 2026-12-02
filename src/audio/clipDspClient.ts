/**
 * Runs clip DSP off the UI thread when the platform has workers, and falls
 * back to the same pure functions otherwise (unit tests, restricted WebViews),
 * so a long clip never freezes the studio while it is processed.
 */

import { applyClipProcess, spectrogram, type ClipAudio, type ClipProcess, type Spectrogram } from './clipDsp';
import { separateStems, type Stems } from './stems';

type Reply = { ok: boolean; audio?: ClipAudio; stems?: Stems; spectrogram?: Spectrogram; error?: string };

function runInWorker<T>(
  message: Record<string, unknown>,
  audio: ClipAudio,
  pick: (reply: Reply) => T | undefined,
  fallback: () => T,
): Promise<T> {
  if (typeof Worker === 'undefined' || !audio.channels.length) return Promise.resolve(fallback());
  try {
    return new Promise<T>((resolve, reject) => {
      const worker = new Worker(new URL('./clipDsp.worker.ts', import.meta.url), { type: 'module' });
      let settled = false;
      const finish = (fn: () => void) => {
        if (settled) return;
        settled = true;
        worker.terminate();
        fn();
      };
      worker.onmessage = (event: MessageEvent<Reply>) => {
        const value = event.data.ok ? pick(event.data) : undefined;
        finish(() =>
          value !== undefined ? resolve(value) : reject(new Error(event.data.error ?? 'Clip processing failed')),
        );
      };
      // A worker that cannot start (CSP, missing module) still gets the job done.
      worker.onerror = () => finish(() => resolve(fallback()));
      // Copies, because transferring the live AudioBuffer lanes would detach
      // them and silence the clip that is still playing.
      const copies = audio.channels.map((lane) => lane.slice());
      worker.postMessage(
        { ...message, audio: { sampleRate: audio.sampleRate, channels: copies } },
        copies.map((lane) => lane.buffer),
      );
    });
  } catch {
    return Promise.resolve(fallback());
  }
}

export function processClipOffThread(audio: ClipAudio, process: ClipProcess): Promise<ClipAudio> {
  return runInWorker({ op: 'process', process }, audio, (r) => r.audio, () => applyClipProcess(audio, process));
}

export function separateStemsOffThread(audio: ClipAudio): Promise<Stems> {
  return runInWorker({ op: 'stems' }, audio, (r) => r.stems, () => separateStems(audio));
}

export function spectrogramOffThread(audio: ClipAudio, maxColumns = 1200): Promise<Spectrogram> {
  return runInWorker(
    { op: 'spectrogram', maxColumns },
    audio,
    (r) => r.spectrogram,
    () => spectrogram(audio, maxColumns),
  );
}
