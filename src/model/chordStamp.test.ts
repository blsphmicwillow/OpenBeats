import { describe, expect, it } from 'vitest';
import { chordStamp, stampPitches } from './chordStamp';

const MAJOR = [0, 2, 4, 5, 7, 9, 11];
const MINOR = [0, 2, 3, 5, 7, 8, 10];

describe('chord stamps', () => {
  it('stacks fixed shapes on the clicked note', () => {
    expect(stampPitches(chordStamp('maj'), 60, 0, [])).toEqual([60, 64, 67]);
    expect(stampPitches(chordStamp('min7'), 57, 0, [])).toEqual([57, 60, 64, 67]);
    expect(stampPitches(chordStamp('off'), 61, 0, [])).toEqual([61]);
    expect(stampPitches(chordStamp('nope'), 61, 0, [])).toEqual([61]);
    expect(stampPitches(chordStamp('octave'), 120, 0, [])).toEqual([120]);
  });

  it('builds the diatonic triad on each degree of C major', () => {
    const triad = chordStamp('key3');
    expect(stampPitches(triad, 60, 0, MAJOR)).toEqual([60, 64, 67]); // C
    expect(stampPitches(triad, 62, 0, MAJOR)).toEqual([62, 65, 69]); // Dm
    expect(stampPitches(triad, 71, 0, MAJOR)).toEqual([71, 74, 77]); // B dim
  });

  it('builds sevenths in A minor and snaps an out-of-key click down', () => {
    expect(stampPitches(chordStamp('key7'), 57, 9, MINOR)).toEqual([57, 60, 64, 67]); // Am7
    expect(stampPitches(chordStamp('key3'), 56, 9, MINOR)).toEqual([55, 59, 62]); // G# → G major
  });

  it('falls back to major shapes with no scale', () => {
    expect(stampPitches(chordStamp('key3'), 62, 0, [])).toEqual([62, 66, 69]);
    expect(stampPitches(chordStamp('key7'), 62, 0, [])).toEqual([62, 66, 69, 73]);
  });
});
