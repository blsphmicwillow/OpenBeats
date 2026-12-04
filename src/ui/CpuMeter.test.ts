import { describe, expect, it } from 'vitest';
import { cpuLevel } from './CpuMeter';

describe('cpuLevel', () => {
  it('grades render share into ok, warn and hot', () => {
    expect(cpuLevel(0.2)).toBe('ok');
    expect(cpuLevel(0.6)).toBe('warn');
    expect(cpuLevel(0.89)).toBe('warn');
    expect(cpuLevel(0.9)).toBe('hot');
    expect(cpuLevel(2)).toBe('hot');
  });
});
