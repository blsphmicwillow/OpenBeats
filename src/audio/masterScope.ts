/**
 * Reads the latest master audio from whichever engine is playing, for the
 * analyzer panel: the native Rust engine's rendered-audio ring, or a Web Audio
 * tap on the master bus.
 */

import { engine } from './engine';
import { isNative } from '../lib/native';

export interface ScopeBlock {
  sampleRate: number;
  left: Float32Array;
  right: Float32Array;
}

/** Splits the native payload: little-endian f32 sample rate, then interleaved stereo. */
export function decodeScopeBytes(bytes: ArrayBuffer): ScopeBlock | null {
  if (bytes.byteLength < 12) return null;
  const view = new DataView(bytes);
  const sampleRate = view.getFloat32(0, true);
  const frames = Math.floor((bytes.byteLength - 4) / 8);
  const left = new Float32Array(frames);
  const right = new Float32Array(frames);
  for (let i = 0; i < frames; i++) {
    left[i] = view.getFloat32(4 + i * 8, true);
    right[i] = view.getFloat32(8 + i * 8, true);
  }
  return { sampleRate, left, right };
}

export async function readMasterScope(nativePlaying: boolean): Promise<ScopeBlock | null> {
  if (nativePlaying && isNative()) {
    try {
      const { invokeNative } = await import('../lib/native');
      return decodeScopeBytes(await invokeNative<ArrayBuffer>('master_scope', { seconds: 0.6 }));
    } catch {
      return null;
    }
  }
  return engine.masterScope();
}
