/**
 * Reference track: a finished song you compare your mix against. Pure maths
 * for loudness matching and keeping the reference in step with the transport.
 */

/** Largest boost or cut loudness matching applies, in dB. */
export const MAX_MATCH_DB = 24;

/**
 * Gain that makes the reference as loud as the mix. 1 (no change) when either
 * loudness is unknown or silent, and limited to ±24 dB.
 */
export function matchGain(referenceLufs: number, mixLufs: number | null): number {
  if (mixLufs === null || !Number.isFinite(mixLufs) || !Number.isFinite(referenceLufs)) return 1;
  const db = Math.max(-MAX_MATCH_DB, Math.min(MAX_MATCH_DB, mixLufs - referenceLufs));
  return 10 ** (db / 20);
}

export function gainDb(gain: number): string {
  const db = 20 * Math.log10(gain);
  if (Math.abs(db) < 0.05) return '0.0 dB';
  return `${db > 0 ? '+' : ''}${db.toFixed(1)} dB`;
}

/**
 * Where to play the reference from: the song position, wrapped into the
 * reference's length so a long arrangement loops it rather than going silent.
 */
export function referenceOffset(songSeconds: number, duration: number, startAt = 0): number {
  if (!(duration > 0)) return 0;
  const t = Math.max(0, songSeconds + startAt);
  return t % duration;
}
