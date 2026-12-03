import { describe, expect, it } from 'vitest';
import { planFrozenStart } from './frozenTransport';

describe('frozen transport timing', () => {
  it('continues on the next consecutive step', () => {
    expect(planFrozenStart(1, 0)).toBe('continue');
    expect(planFrozenStart(63, 62)).toBe('continue');
  });

  it('restarts on a loop wrap, a seek and the first step', () => {
    expect(planFrozenStart(0, 63)).toBe('restart');
    expect(planFrozenStart(8, 3)).toBe('restart');
    expect(planFrozenStart(0, null)).toBe('restart');
  });
});
