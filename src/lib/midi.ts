/**
 * MIDI keyboard input: message parsing and take recording. Pure; the device
 * backends live in midiInput.ts.
 */

export type MidiEvent =
  | { type: 'on'; pitch: number; velocity: number }
  | { type: 'off'; pitch: number }
  | { type: 'sustain'; down: boolean }
  /** Any other control change; value is 0..1, channel 0..15. */
  | { type: 'cc'; controller: number; value: number; channel: number };

/** Reads one complete MIDI message on any channel. Returns null for anything we do not use. */
export function parseMidi(bytes: ArrayLike<number>): MidiEvent | null {
  if (bytes.length < 3) return null;
  const status = bytes[0] & 0xf0;
  const data1 = bytes[1] & 0x7f;
  const data2 = bytes[2] & 0x7f;
  if (status === 0x90 && data2 > 0) return { type: 'on', pitch: data1, velocity: data2 / 127 };
  if (status === 0x80 || status === 0x90) return { type: 'off', pitch: data1 };
  if (status === 0xb0 && data1 === 64) return { type: 'sustain', down: data2 >= 64 };
  if (status === 0xb0) return { type: 'cc', controller: data1, value: data2 / 127, channel: bytes[0] & 0x0f };
  return null;
}

export interface RecordedNote {
  pitch: number;
  start: number;
  len: number;
  vel: number;
}

interface Sounding {
  start: number;
  vel: number;
  /** Key released while the pedal was down. */
  released: boolean;
}

/**
 * Collects one recording pass. Positions are fractional 16th steps; finished
 * notes come back from the call that ends them.
 */
export class MidiTake {
  private readonly snap: number;
  private sounding = new Map<number, Sounding>();
  private pedalDown = false;

  constructor(opts: { snap: number }) {
    this.snap = opts.snap > 0 ? opts.snap : 0;
  }

  private finishNote(pitch: number, at: number): RecordedNote {
    const note = this.sounding.get(pitch)!;
    this.sounding.delete(pitch);
    const raw = Math.max(0, at - note.start);
    if (!this.snap) return { pitch, start: note.start, len: raw, vel: note.vel };
    const start = Math.max(0, Math.round(note.start / this.snap) * this.snap);
    const len = Math.max(this.snap, Math.round(raw / this.snap) * this.snap);
    return { pitch, start, len, vel: note.vel };
  }

  noteOn(pitch: number, velocity: number, at: number): RecordedNote[] {
    const ended = this.sounding.has(pitch) ? [this.finishNote(pitch, at)] : [];
    this.sounding.set(pitch, { start: at, vel: velocity, released: false });
    return ended;
  }

  noteOff(pitch: number, at: number): RecordedNote[] {
    const note = this.sounding.get(pitch);
    if (!note) return [];
    if (this.pedalDown) {
      note.released = true;
      return [];
    }
    return [this.finishNote(pitch, at)];
  }

  pedal(down: boolean, at: number): RecordedNote[] {
    this.pedalDown = down;
    if (down) return [];
    return [...this.sounding.entries()].filter(([, n]) => n.released).map(([pitch]) => this.finishNote(pitch, at));
  }

  /** Ends every sounding note, e.g. when the transport stops. */
  finish(at: number): RecordedNote[] {
    return [...this.sounding.keys()].map((pitch) => this.finishNote(pitch, at));
  }
}
