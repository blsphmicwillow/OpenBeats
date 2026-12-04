import { beforeEach, describe, expect, it } from 'vitest';
import { blankProject } from './model/defaults';
import { currentPattern, useApp } from './store';

describe('step logic actions', () => {
  beforeEach(() => {
    useApp.setState({ project: blankProject() });
  });

  it('sets and clears chance, ratchet and condition on one step, one undo each', () => {
    const ch = useApp.getState().project.channels[0].id;
    useApp.getState().toggleStep(ch, 4);
    const step = () => currentPattern(useApp.getState().project)!.notes[ch].find((n) => n.start === 4)!;
    useApp.getState().setStepLogic(ch, 4, { chance: 0.5 });
    useApp.getState().setStepLogic(ch, 4, { ratchet: 3 });
    useApp.getState().setStepLogic(ch, 4, { cond: { n: 9, of: 4 } });
    expect(step()).toMatchObject({ chance: 0.5, ratchet: 3, cond: { n: 4, of: 4 } });
    useApp.getState().undo();
    expect(step().cond).toBeUndefined();
    useApp.getState().setStepLogic(ch, 4, { chance: 1, ratchet: 1, cond: undefined });
    expect('chance' in step() || 'ratchet' in step() || 'cond' in step()).toBe(false);
  });

  it('re-rolling sets a new seed', () => {
    const before = useApp.getState().project.seed ?? 0;
    useApp.getState().rerollChance();
    expect(useApp.getState().project.seed).not.toBe(before);
    expect(useApp.getState().project.seed).toBeGreaterThan(0);
  });
});
