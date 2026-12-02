import { describe, expect, it } from 'vitest';
import { processedClipPatch, processedName } from './clipEdit';
import type { AudioClip, MediaRef } from '../model/audioClip';

const ref: MediaRef = { path: 'idb://openbeats-media/abc', hash: 'abc', mime: 'audio/wav', bytes: 10, name: 'vox (x).wav' };
const clip = {
  id: 'ac1',
  sample_id: 'smp1',
  media_ref: { ...ref, hash: 'old', name: 'vox.mp3' },
  start_tick: 960,
  length_ticks: 1920,
  source_offset_ticks: 480,
  gain: 1,
  pan: 0,
  pitch_cents: 0,
  stretch_ratio: 1,
  fade_in: 120,
  fade_out: 240,
  loop_mode: 'off',
  name: 'vox.mp3',
  track: 0,
} as AudioClip;

describe('clip edit patches', () => {
  it('names the new media after the original and the process', () => {
    expect(processedName('vox.mp3', { kind: 'stretch', ratio: 1.25 })).toBe('vox (stretch ×1.25).wav');
    expect(processedName('kick', { kind: 'pitch', cents: -300 })).toBe('kick (pitch -300c).wav');
    expect(processedName('pad.flac', { kind: 'amplify', db: 3 })).toBe('pad (+3 dB).wav');
    // Chained edits keep only the latest label.
    expect(processedName('vox (stretch ×1.5) (pitch +700c).wav', { kind: 'invert' })).toBe('vox (inverted).wav');
    expect(processedName('take (2).wav', { kind: 'dc' })).toBe('take (2) (DC removed).wav');
  });

  it('a stretch rescales length, slip and fades with the audio', () => {
    const patch = processedClipPatch(clip, { kind: 'stretch', ratio: 1.5 }, ref, 'smp2');
    expect(patch).toMatchObject({
      sample_id: 'smp2',
      media_ref: ref,
      length_ticks: 2880,
      source_offset_ticks: 720,
      fade_in: 180,
      fade_out: 360,
    });
    expect(patch.start_tick).toBeUndefined();
  });

  it('other processes keep position and length', () => {
    const patch = processedClipPatch(clip, { kind: 'denoise' }, ref, 'smp2');
    expect(patch).toEqual({ sample_id: 'smp2', media_ref: ref, name: ref.name });
  });
});
