import { describe, expect, it } from 'vitest';
import { duckLevel, duckTargets, normalizeSidechain, sidechainCandidates } from './sidechain';

describe('sidechain', () => {
  it('maps amount to a dip level', () => {
    expect(duckLevel(0)).toBe(1);
    expect(duckLevel(1)).toBeCloseTo(0.1);
    expect(duckLevel(5)).toBeCloseTo(0.1);
  });

  it('repairs saved settings', () => {
    const ids = [0, 1, 2];
    expect(normalizeSidechain({ from: 1, amount: 0.5 }, 2, ids)).toEqual({ from: 1, amount: 0.5 });
    expect(normalizeSidechain({ from: 1, amount: 3 }, 2, ids)).toEqual({ from: 1, amount: 1 });
    expect(normalizeSidechain({ from: 1 }, 2, ids)).toEqual({ from: 1, amount: 0.6 });
    expect(normalizeSidechain({ from: 2, amount: 0.5 }, 2, ids)).toBeNull();
    expect(normalizeSidechain({ from: 9, amount: 0.5 }, 2, ids)).toBeNull();
    expect(normalizeSidechain(null, 2, ids)).toBeNull();
  });

  it('finds the strips a key ducks and the keys a strip can use', () => {
    const project = {
      strips: [
        { id: 0, sidechain: null },
        { id: 1, sidechain: null },
        { id: 2, sidechain: { from: 1, amount: 0.7 } },
        { id: 3, sidechain: { from: 1, amount: 0 } },
      ],
    } as never;
    expect(duckTargets(project, 1).map((s) => s.id)).toEqual([2]);
    expect(sidechainCandidates(project, 2).map((s) => s.id)).toEqual([1, 3]);
  });
});
