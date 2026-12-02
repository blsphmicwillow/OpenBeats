/**
 * Clip-processing worker. All maths lives in `clipDsp.ts` and `stems.ts`,
 * which are unit-tested without a worker; this file only moves audio across
 * the thread boundary.
 */

import { applyClipProcess, type ClipAudio, type ClipProcess } from './clipDsp';
import { separateStems, STEM_NAMES } from './stems';

export type ClipWorkerRequest =
  | { op?: 'process'; audio: ClipAudio; process: ClipProcess }
  | { op: 'stems'; audio: ClipAudio };

const post = (message: unknown, transfer: Transferable[] = []) =>
  (self as unknown as Worker).postMessage(message, transfer);

self.onmessage = (event: MessageEvent<ClipWorkerRequest>) => {
  try {
    const request = event.data;
    if (request.op === 'stems') {
      const stems = separateStems(request.audio);
      post(
        { ok: true, stems },
        STEM_NAMES.flatMap((name) => stems[name].channels.map((lane) => lane.buffer)),
      );
      return;
    }
    const result = applyClipProcess(request.audio, request.process);
    post({ ok: true, audio: result }, result.channels.map((lane) => lane.buffer));
  } catch (error) {
    post({ ok: false, error: error instanceof Error ? error.message : String(error) });
  }
};
