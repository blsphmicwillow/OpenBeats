/**
 * Retrospective MIDI capture: every note you play is remembered, armed or
 * not, so a good idea played while nothing was recording can still be kept.
 * "Capture" turns the last phrase (everything since a pause of a few
 * seconds) into notes.
 *
 * Played while the transport rolled, notes keep their song positions. Played
 * while stopped, the phrase starts on step 0 and seconds become steps at the
 * project tempo.
 */
import { MidiTake, type RecordedNote } from '../lib/midi';
import { stepsToSeconds } from '../audio/sequencer';

export type CaptureEvent =
  | { type: 'on'; pitch: number; vel: number; time: number; step: number | null }
  | { type: 'off'; pitch: number; time: number; step: number | null }
  | { type: 'pedal'; down: boolean; time: number; step: number | null };

export class MidiCaptureBuffer {
  private events: CaptureEvent[] = [];

  constructor(
    private readonly maxEvents = 4000,
    /** Seconds kept. */
    private readonly maxAge = 300,
  ) {}

  push(event: CaptureEvent): void {
    this.events.push(event);
    const oldest = event.time - this.maxAge;
    let drop = 0;
    while (drop < this.events.length && (this.events.length - drop > this.maxEvents || this.events[drop].time < oldest)) drop++;
    if (drop) this.events.splice(0, drop);
  }

  clear(): void {
    this.events = [];
  }

  get size(): number {
    return this.events.length;
  }

  /** Note-ons remembered (what the Capture button counts). */
  get notes(): number {
    return this.events.filter((e) => e.type === 'on').length;
  }

  /**
   * The last phrase: events after the most recent pause longer than `gap`
   * seconds during which no key was held.
   */
  phrase(gap = 4): CaptureEvent[] {
    const held = new Set<number>();
    let start = 0;
    let lastTime = -Infinity;
    this.events.forEach((event, index) => {
      if (event.type === 'on' && held.size === 0 && event.time - lastTime > gap) start = index;
      if (event.type === 'on') held.add(event.pitch);
      else if (event.type === 'off') held.delete(event.pitch);
      lastTime = event.time;
    });
    const out = this.events.slice(start);
    // A phrase starts with a key going down.
    const first = out.findIndex((e) => e.type === 'on');
    return first < 0 ? [] : out.slice(first);
  }
}

export interface CapturedPhrase {
  notes: RecordedNote[];
  /** True when every note was played while the transport rolled. */
  rolling: boolean;
  /** Length of the phrase in steps (last note end). */
  length: number;
}

/**
 * Turns a phrase into notes. `now` closes keys still held; `snap` (steps,
 * 0 = off) quantizes like recording does.
 */
export function captureNotes(events: CaptureEvent[], opts: { bpm: number; now: number; snap: number }): CapturedPhrase {
  const ons = events.filter((e) => e.type === 'on');
  if (!ons.length) return { notes: [], rolling: false, length: 0 };
  const rolling = events.every((e) => e.step !== null);
  const stepSec = stepsToSeconds(1, opts.bpm);
  const t0 = ons[0].time;
  // Stopped: position = seconds since the first note, in steps.
  const at = (e: CaptureEvent) => (rolling ? (e.step as number) : (e.time - t0) / stepSec);
  const take = new MidiTake({ snap: opts.snap });
  const notes: RecordedNote[] = [];
  for (const event of events) {
    if (event.type === 'on') notes.push(...take.noteOn(event.pitch, event.vel, at(event)));
    else if (event.type === 'off') notes.push(...take.noteOff(event.pitch, at(event)));
    else notes.push(...take.pedal(event.down, at(event)));
  }
  const end = rolling ? (events[events.length - 1].step as number) : (opts.now - t0) / stepSec;
  notes.push(...take.finish(Math.max(end, ...notes.map((n) => n.start))));
  for (const note of notes) if (note.len <= 0) note.len = opts.snap || 0.25;
  notes.sort((a, b) => a.start - b.start || a.pitch - b.pitch);
  const length = notes.reduce((max, n) => Math.max(max, n.start + n.len), 0);
  return { notes, rolling, length };
}
