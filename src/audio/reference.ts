/**
 * Reference track playback. It runs in its own small Web Audio context so it
 * works the same next to the Web Audio engine and the native one.
 */

import { integratedLoudness } from './loudness';

let ctx: AudioContext | null = null;
let buffer: AudioBuffer | null = null;
let source: AudioBufferSourceNode | null = null;
let gainNode: GainNode | null = null;

function context(): AudioContext {
  if (!ctx) {
    const Ctor = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    ctx = new Ctor();
    gainNode = ctx.createGain();
    gainNode.connect(ctx.destination);
  }
  return ctx;
}

/** Decodes a file and measures its integrated loudness. */
export async function decodeReference(file: Blob): Promise<{ buffer: AudioBuffer; lufs: number }> {
  const bytes = await file.arrayBuffer();
  const decoded = await context().decodeAudioData(bytes);
  const left = decoded.getChannelData(0);
  const right = decoded.numberOfChannels > 1 ? decoded.getChannelData(1) : left;
  return { buffer: decoded, lufs: integratedLoudness(left, right, decoded.sampleRate) };
}

export function setReferenceBuffer(next: AudioBuffer | null) {
  stopReference();
  buffer = next;
}

export function referenceLoaded(): boolean {
  return buffer !== null;
}

export function referencePlaying(): boolean {
  return source !== null;
}

/** Starts (or restarts) the reference at `offset` seconds with a loop over the whole file. */
export function playReference(offset: number, gain: number) {
  if (!buffer) return;
  stopReference();
  const c = context();
  void c.resume();
  const node = c.createBufferSource();
  node.buffer = buffer;
  node.loop = true;
  node.connect(gainNode!);
  gainNode!.gain.setValueAtTime(gain, c.currentTime);
  node.start(c.currentTime + 0.01, Math.max(0, Math.min(offset, buffer.duration - 0.001)));
  source = node;
}

export function setReferenceGain(gain: number) {
  if (!ctx || !gainNode) return;
  gainNode.gain.setTargetAtTime(gain, ctx.currentTime, 0.02);
}

export function stopReference() {
  if (!source) return;
  try {
    source.stop();
  } catch {
    /* already stopped */
  }
  source.disconnect();
  source = null;
}
