/**
 * Recording count-in: one or two bars of metronome clicks before a take
 * starts, so you come in on the downbeat.
 */

export const COUNT_IN_OPTIONS = [0, 1, 2] as const;
export type CountInBars = (typeof COUNT_IN_OPTIONS)[number];

export function normalizeCountIn(raw: unknown): CountInBars {
  return COUNT_IN_OPTIONS.includes(raw as CountInBars) ? (raw as CountInBars) : 0;
}

/** Click times (seconds from now) for a count-in, accenting each bar's first beat. */
export function countInClicks(bars: number, bpm: number): { at: number; accent: boolean; beatsLeft: number }[] {
  const beats = Math.max(0, Math.round(bars)) * 4;
  const beatSec = 60 / Math.max(1, bpm);
  return Array.from({ length: beats }, (_, i) => ({ at: i * beatSec, accent: i % 4 === 0, beatsLeft: beats - i }));
}

/** Total count-in length in seconds. */
export function countInSeconds(bars: number, bpm: number): number {
  return Math.max(0, Math.round(bars)) * 4 * (60 / Math.max(1, bpm));
}

/** A count-in runs only when starting a recording from stopped (not for session launches). */
export function wantsCountIn(
  bars: number,
  transport: { playing: boolean; record: boolean; recordAudio: boolean; sessionMode: boolean },
): boolean {
  return bars > 0 && !transport.playing && !transport.sessionMode && (transport.record || transport.recordAudio);
}
