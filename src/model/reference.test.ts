import { describe, expect, it } from 'vitest';
import { gainDb, matchGain, referenceOffset } from './reference';

describe('reference track', () => {
  it('turns a louder reference down to the mix and a quieter one up', () => {
    expect(20 * Math.log10(matchGain(-8, -14))).toBeCloseTo(-6, 6);
    expect(20 * Math.log10(matchGain(-20, -14))).toBeCloseTo(6, 6);
    expect(gainDb(matchGain(-8, -14))).toBe('-6.0 dB');
    expect(gainDb(1)).toBe('0.0 dB');
  });

  it('leaves the gain alone when a loudness is unknown, and caps the change', () => {
    expect(matchGain(-10, null)).toBe(1);
    expect(matchGain(-10, -Infinity)).toBe(1);
    expect(matchGain(-Infinity, -10)).toBe(1);
    expect(20 * Math.log10(matchGain(-60, -6))).toBeCloseTo(24, 6);
  });

  it('follows the song position and wraps past the reference end', () => {
    expect(referenceOffset(12.5, 180)).toBe(12.5);
    expect(referenceOffset(190, 180)).toBe(10);
    expect(referenceOffset(5, 180, 30)).toBe(35);
    expect(referenceOffset(5, 0)).toBe(0);
  });
});
