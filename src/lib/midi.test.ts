import { describe, expect, it } from 'vitest';
import { MidiTake, parseMidi } from './midi';

describe('parseMidi', () => {
  it('reads note on, note off and velocity-0 note on on any channel', () => {
    expect(parseMidi([0x90, 60, 127])).toEqual({ type: 'on', pitch: 60, velocity: 1 });
    expect(parseMidi([0x9f, 61, 64])).toEqual({ type: 'on', pitch: 61, velocity: 64 / 127 });
    expect(parseMidi([0x80, 60, 30])).toEqual({ type: 'off', pitch: 60 });
    expect(parseMidi([0x93, 60, 0])).toEqual({ type: 'off', pitch: 60 });
  });

  it('reads other control changes with their channel', () => {
    expect(parseMidi([0xb0, 1, 127])).toEqual({ type: 'cc', controller: 1, value: 1, channel: 0 });
    expect(parseMidi([0xb3, 21, 0])).toEqual({ type: 'cc', controller: 21, value: 0, channel: 3 });
  });

  it('reads the sustain pedal and ignores everything else', () => {
    expect(parseMidi([0xb0, 64, 127])).toEqual({ type: 'sustain', down: true });
    expect(parseMidi([0xb2, 64, 10])).toEqual({ type: 'sustain', down: false });
    expect(parseMidi([0xf8])).toBeNull();
    expect(parseMidi([0x90, 60])).toBeNull();
    expect(parseMidi(new Uint8Array([0xe0, 0, 64]))).toBeNull();
  });
});

describe('MidiTake', () => {
  it('turns on/off pairs into notes with real length and velocity', () => {
    const take = new MidiTake({ snap: 0 });
    take.noteOn(60, 0.5, 2.1);
    const [played] = take.noteOff(60, 5.6);
    expect(played).toMatchObject({ pitch: 60, start: 2.1, vel: 0.5 });
    expect(played.len).toBeCloseTo(3.5);
  });

  it('holds released notes while the pedal is down', () => {
    const take = new MidiTake({ snap: 0 });
    take.pedal(true, 0);
    take.noteOn(60, 1, 1);
    expect(take.noteOff(60, 2)).toEqual([]);
    expect(take.pedal(false, 4)).toEqual([{ pitch: 60, start: 1, len: 3, vel: 1 }]);
  });

  it('ends a held pitch when it is struck again', () => {
    const take = new MidiTake({ snap: 0 });
    take.pedal(true, 0);
    take.noteOn(60, 1, 0);
    take.noteOff(60, 1);
    expect(take.noteOn(60, 0.8, 2)).toEqual([{ pitch: 60, start: 0, len: 2, vel: 1 }]);
    expect(take.noteOff(60, 2.5)).toEqual([]);
    expect(take.pedal(false, 3)).toEqual([{ pitch: 60, start: 2, len: 1, vel: 0.8 }]);
  });

  it('snaps starts and keeps at least one snap unit of length', () => {
    const take = new MidiTake({ snap: 1 });
    take.noteOn(64, 0.7, 3.4);
    expect(take.noteOff(64, 3.5)).toEqual([{ pitch: 64, start: 3, len: 1, vel: 0.7 }]);
    take.noteOn(65, 0.7, 3.6);
    expect(take.noteOff(65, 6.2)).toEqual([{ pitch: 65, start: 4, len: 3, vel: 0.7 }]);
  });

  it('finishes every sounding note at the end of a take', () => {
    const take = new MidiTake({ snap: 0 });
    take.noteOn(60, 1, 0);
    take.noteOn(67, 1, 1);
    expect(take.finish(4).map((n) => n.pitch).sort()).toEqual([60, 67]);
    expect(take.finish(5)).toEqual([]);
  });

  it('ignores a note-off with no note-on', () => {
    expect(new MidiTake({ snap: 0 }).noteOff(60, 1)).toEqual([]);
  });
});
