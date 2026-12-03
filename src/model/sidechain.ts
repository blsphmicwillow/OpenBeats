/**
 * Sidechain ducking: a strip dips while another strip (the key, usually the
 * kick) plays. The native engine follows the key's level sample by sample.
 * Web Audio has no sidechain input, so it dips on every note the key strip's
 * channels play, a trigger ducker that sounds the same for drum keys.
 */

import type { Project, Strip } from './types';

export interface SidechainSetting {
  /** Key strip id. */
  from: number;
  /** 0 (off) to 1 (deepest). */
  amount: number;
}

export const DUCK_ATTACK = 0.003;
export const DUCK_HOLD = 0.04;
export const DUCK_RELEASE = 0.12;

/** Gain the ducked strip falls to on a key hit: amount 1 is -20 dB. */
export function duckLevel(amount: number): number {
  return 1 - 0.9 * Math.max(0, Math.min(1, amount));
}

export function normalizeSidechain(raw: unknown, stripId: number, stripIds: readonly number[]): SidechainSetting | null {
  if (!raw || typeof raw !== 'object') return null;
  const value = raw as Partial<SidechainSetting>;
  if (!Number.isInteger(value.from) || value.from === stripId || !stripIds.includes(value.from as number)) return null;
  const amount = Number(value.amount);
  return { from: value.from as number, amount: Number.isFinite(amount) ? Math.max(0, Math.min(1, amount)) : 0.6 };
}

/** Strips ducked by `keyStrip`. */
export function duckTargets(project: Pick<Project, 'strips'>, keyStrip: number): Strip[] {
  return project.strips.filter(
    (strip) => strip.sidechain && strip.sidechain.from === keyStrip && strip.id !== keyStrip && strip.sidechain.amount > 0,
  );
}

/** Strips that would make a loop if `strip` were keyed from them (it never keys from itself). */
export function sidechainCandidates(project: Pick<Project, 'strips'>, stripId: number): Strip[] {
  return project.strips.filter((strip) => strip.id !== stripId && strip.id !== 0);
}
