import { describe, expect, it } from 'vitest';
import { captureNotes, MidiCaptureBuffer, type CaptureEvent } from './midiCapture';

const on = (pitch: number, time: number, step: number | null = null): CaptureEvent => ({ type: 'on', pitch, vel: 0.8, time, step });
const off = (pitch: number, time: number, step: number | null = null): CaptureEvent => ({ type: 'off', pitch, time, step });

describe('MIDI capture buffer', () => {
  it('keeps only the last phrase after a pause with no keys held', () => {
    const buffer = new MidiCaptureBuffer();
    [on(60, 0), off(60, 0.2), on(62, 10), off(62, 10.5), on(64, 11), off(64, 11.2)].forEach((e) => buffer.push(e));
    const phrase = buffer.phrase(4);
    expect(phrase.filter((e) => e.type === 'on').map((e) => (e as { pitch: number }).pitch)).toEqual([62, 64]);
    expect(buffer.notes).toBe(3);
  });

  it('a held key bridges a long gap', () => {
    const buffer = new MidiCaptureBuffer();
    [on(60, 0), on(64, 6), off(60, 7), off(64, 7.5)].forEach((e) => buffer.push(e));
    expect(buffer.phrase(4).filter((e) => e.type === 'on')).toHaveLength(2);
  });

  it('forgets old events', () => {
    const buffer = new MidiCaptureBuffer(3, 100);
    [on(60, 0), off(60, 1), on(61, 2), off(61, 3)].forEach((e) => buffer.push(e));
    expect(buffer.size).toBe(3);
    buffer.push(on(70, 500));
    expect(buffer.size).toBe(1);
  });
});

describe('captureNotes', () => {
  it('stopped: starts at step 0, converts seconds at the tempo', () => {
    // 120 BPM: one step is 0.125 s.
    const phrase = captureNotes([on(60, 5), off(60, 5.25), on(64, 5.5), off(64, 5.75)], { bpm: 120, now: 6, snap: 0 });
    expect(phrase.rolling).toBe(false);
    expect(phrase.notes.map((n) => [n.pitch, n.start, n.len])).toEqual([
      [60, 0, 2],
      [64, 4, 2],
    ]);
    expect(phrase.length).toBe(6);
  });

  it('rolling: keeps transport positions', () => {
    const phrase = captureNotes([on(60, 1, 33), off(60, 1.2, 34.5)], { bpm: 120, now: 2, snap: 1 });
    expect(phrase.rolling).toBe(true);
    expect(phrase.notes).toEqual([{ pitch: 60, start: 33, len: 2, vel: 0.8 }]);
  });

  it('closes keys still held at capture time and handles an empty phrase', () => {
    const phrase = captureNotes([on(60, 0)], { bpm: 120, now: 0.5, snap: 0 });
    expect(phrase.notes[0]).toMatchObject({ start: 0, len: 4 });
    expect(captureNotes([], { bpm: 120, now: 0, snap: 0 }).notes).toEqual([]);
  });
});
