/**
 * Runs a clip process off the UI thread when the platform has workers, and
 * falls back to the same pure function otherwise (unit tests, restricted
 * WebViews), so a long clip never freezes the studio while it is stretched.
 */

import { applyClipProcess, type ClipAudio, type ClipProcess } from './clipDsp';

export function processClipOffThread(audio: ClipAudio, process: ClipProcess): Promise<ClipAudio> {
  const fallback = () => Promise.resolve(applyClipProcess(audio, process));
  if (typeof Worker === 'undefined' || !audio.channels.length) return fallback();
  try {
    return new Promise<ClipAudio>((resolve, reject) => {
      const worker = new Worker(new URL('./clipDsp.worker.ts', import.meta.url), { type: 'module' });
      let settled = false;
      const finish = (fn: () => void) => {
        if (settled) return;
        settled = true;
        worker.terminate();
        fn();
      };
      worker.onmessage = (event: MessageEvent<{ ok: boolean; audio?: ClipAudio; error?: string }>) => {
        const { ok, audio: result, error } = event.data;
        finish(() => (ok && result ? resolve(result) : reject(new Error(error ?? 'Clip processing failed'))));
      };
      // A worker that cannot start (CSP, missing module) still gets the edit done.
      worker.onerror = () => finish(() => resolve(applyClipProcess(audio, process)));
      // Copies, because transferring the live AudioBuffer lanes would detach
      // them and silence the clip that is still playing.
      const copies = audio.channels.map((lane) => lane.slice());
      worker.postMessage(
        { audio: { sampleRate: audio.sampleRate, channels: copies }, process },
        copies.map((lane) => lane.buffer),
      );
    });
  } catch {
    return fallback();
  }
}
