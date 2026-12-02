/**
 * Clip-processing worker. All maths lives in `clipDsp.ts`, which is unit-tested
 * without a worker; this file only moves the audio across the thread boundary.
 */

import { applyClipProcess, type ClipAudio, type ClipProcess } from './clipDsp';

export interface ClipProcessRequest {
  audio: ClipAudio;
  process: ClipProcess;
}

self.onmessage = (event: MessageEvent<ClipProcessRequest>) => {
  try {
    const result = applyClipProcess(event.data.audio, event.data.process);
    (self as unknown as Worker).postMessage(
      { ok: true, audio: result },
      result.channels.map((lane) => lane.buffer),
    );
  } catch (error) {
    (self as unknown as Worker).postMessage({
      ok: false,
      error: error instanceof Error ? error.message : String(error),
    });
  }
};
