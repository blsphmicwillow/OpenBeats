import { describe, expect, it } from 'vitest';
import { countInClicks, countInSeconds, normalizeCountIn, wantsCountIn } from './countIn';

const idle = { playing: false, record: true, recordAudio: false, sessionMode: false };

describe('count-in', () => {
  it('clicks every beat of each bar with the downbeat accented', () => {
    const clicks = countInClicks(1, 120);
    expect(clicks.map((c) => c.at)).toEqual([0, 0.5, 1, 1.5]);
    expect(clicks.map((c) => c.accent)).toEqual([true, false, false, false]);
    expect(clicks.map((c) => c.beatsLeft)).toEqual([4, 3, 2, 1]);
    expect(countInClicks(2, 60).filter((c) => c.accent).map((c) => c.at)).toEqual([0, 4]);
    expect(countInSeconds(2, 120)).toBe(4);
    expect(countInClicks(0, 120)).toEqual([]);
  });

  it('runs only when a recording starts from stopped', () => {
    expect(wantsCountIn(1, idle)).toBe(true);
    expect(wantsCountIn(1, { ...idle, record: false, recordAudio: true })).toBe(true);
    expect(wantsCountIn(0, idle)).toBe(false);
    expect(wantsCountIn(1, { ...idle, record: false })).toBe(false);
    expect(wantsCountIn(1, { ...idle, playing: true })).toBe(false);
    expect(wantsCountIn(1, { ...idle, sessionMode: true })).toBe(false);
  });

  it('repairs the setting', () => {
    expect(normalizeCountIn(2)).toBe(2);
    expect(normalizeCountIn(3)).toBe(0);
    expect(normalizeCountIn(undefined)).toBe(0);
  });
});
