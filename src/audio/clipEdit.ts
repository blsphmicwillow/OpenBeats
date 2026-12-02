/**
 * Destructive audio-clip edits (stretch, pitch, noise reduction, amplify,
 * invert, DC removal).
 *
 * The processed audio becomes new media in the store, under its own SHA-256,
 * and the clip is pointed at it in one undoable project change. The original
 * media is untouched, so undo simply points the clip back at it. Because the
 * result is an ordinary WAV, the browser (Web Audio) and the desktop (Rust
 * engine) play exactly the same samples.
 */

import type { AudioClip, MediaRef } from '../model/audioClip';
import type { ClipProcess } from './clipDsp';

/** Short suffix added to the clip name, e.g. "vox (stretch ×1.25).wav". */
export function processLabel(process: ClipProcess): string {
  switch (process.kind) {
    case 'spectral':
      return `spectral ${process.region.gainDb > 0 ? '+' : ''}${Math.round(process.region.gainDb)} dB`;
    case 'stretch':
      return `stretch ×${+process.ratio.toFixed(3)}`;
    case 'pitch':
      return `pitch ${process.cents > 0 ? '+' : ''}${Math.round(process.cents)}c`;
    case 'denoise':
      return 'denoised';
    case 'amplify':
      return `${process.db > 0 ? '+' : ''}${+process.db.toFixed(1)} dB`;
    case 'invert':
      return 'inverted';
    case 'dc':
      return 'DC removed';
  }
}

/** Labels this module appended earlier, so chained edits keep a short name. */
const LABEL = /\s\((?:spectral [+-]?\d+ dB|stretch ×[\d.]+|pitch [+-]?\d+c|denoised|[+-]?[\d.]+ dB|inverted|DC removed)\)/g;

export function processedName(original: string, process: ClipProcess): string {
  const base = original.replace(/\.[a-z0-9]{2,5}$/i, '').replace(LABEL, '');
  return `${base} (${processLabel(process)}).wav`;
}

/**
 * The model change for a processed clip. A stretch rescales the clip's window
 * and its slip offset with the audio, so the same musical material stays in
 * view; every other process keeps the clip's position and length.
 */
export function processedClipPatch(
  clip: AudioClip,
  process: ClipProcess,
  ref: MediaRef,
  sampleId: string,
): Partial<AudioClip> {
  const patch: Partial<AudioClip> = { sample_id: sampleId, media_ref: ref, name: ref.name };
  if (process.kind === 'stretch') {
    patch.length_ticks = Math.max(1, Math.round(clip.length_ticks * process.ratio));
    patch.source_offset_ticks = Math.max(0, Math.round((clip.source_offset_ticks ?? 0) * process.ratio));
    patch.fade_in = Math.round(clip.fade_in * process.ratio);
    patch.fade_out = Math.round(clip.fade_out * process.ratio);
  }
  return patch;
}
