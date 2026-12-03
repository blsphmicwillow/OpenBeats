/**
 * MIDI learn: links from a hardware controller's CC to a mixer or channel
 * control. Saved with the project, because the targets are this project's
 * strips and channels.
 */

import type { Project } from './types';

export type MidiTarget =
  | { kind: 'strip'; id: number; param: 'gain' | 'pan' }
  | { kind: 'channel'; id: string; param: 'gain' | 'pan' | 'tone' };

export interface MidiLink {
  /** CC number, 0..127. */
  controller: number;
  /** MIDI channel, 0..15. */
  midiChannel: number;
  target: MidiTarget;
}

export function targetKey(target: MidiTarget): string {
  return `${target.kind}:${target.id}:${target.param}`;
}

export function sameTarget(a: MidiTarget, b: MidiTarget): boolean {
  return targetKey(a) === targetKey(b);
}

export function targetRange(target: MidiTarget): [number, number] {
  if (target.param === 'pan') return [-1, 1];
  if (target.param === 'tone') return [0, 1];
  return [0, 1.3];
}

/** Maps a 0..1 controller value onto the target's range; CC 64 is exactly centre pan. */
export function ccToValue(target: MidiTarget, value: number): number {
  const [min, max] = targetRange(target);
  const v = Math.max(0, Math.min(1, value));
  if (target.param === 'pan' && Math.abs(v * 127 - 64) < 0.5) return 0;
  return Number((min + v * (max - min)).toFixed(4));
}

/** Adds a link; one controller drives one target and each target has one controller. */
export function learnLink(links: MidiLink[], controller: number, midiChannel: number, target: MidiTarget): MidiLink[] {
  return [
    ...links.filter(
      (link) => !sameTarget(link.target, target) && !(link.controller === controller && link.midiChannel === midiChannel),
    ),
    { controller, midiChannel, target },
  ];
}

export function unlinkTarget(links: MidiLink[], target: MidiTarget): MidiLink[] {
  return links.filter((link) => !sameTarget(link.target, target));
}

export function linkFor(links: MidiLink[] | undefined, target: MidiTarget): MidiLink | undefined {
  return links?.find((link) => sameTarget(link.target, target));
}

export function linksForCc(links: MidiLink[] | undefined, controller: number, midiChannel: number): MidiLink[] {
  return (links ?? []).filter((link) => link.controller === controller && link.midiChannel === midiChannel);
}

function validTarget(raw: unknown): MidiTarget | null {
  if (!raw || typeof raw !== 'object') return null;
  const t = raw as Record<string, unknown>;
  if (t.kind === 'strip' && Number.isInteger(t.id) && (t.param === 'gain' || t.param === 'pan')) {
    return { kind: 'strip', id: t.id as number, param: t.param };
  }
  if (t.kind === 'channel' && typeof t.id === 'string' && (t.param === 'gain' || t.param === 'pan' || t.param === 'tone')) {
    return { kind: 'channel', id: t.id, param: t.param };
  }
  return null;
}

/** Repairs saved links and drops ones whose strip or channel is gone. */
export function normalizeMidiLinks(raw: unknown, project: Pick<Project, 'strips' | 'channels'>): MidiLink[] {
  if (!Array.isArray(raw)) return [];
  const out: MidiLink[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const link = item as Record<string, unknown>;
    const target = validTarget(link.target);
    const controller = Number(link.controller);
    const midiChannel = Number(link.midiChannel ?? 0);
    if (!target || !Number.isInteger(controller) || controller < 0 || controller > 127) continue;
    if (!Number.isInteger(midiChannel) || midiChannel < 0 || midiChannel > 15) continue;
    const exists =
      target.kind === 'strip'
        ? project.strips.some((s) => s.id === target.id)
        : project.channels.some((c) => c.id === target.id);
    if (exists) out.push({ controller, midiChannel, target });
  }
  return out;
}

/** Human label for toasts and tooltips, e.g. "CC 21 · ch 1". */
export function linkLabel(link: Pick<MidiLink, 'controller' | 'midiChannel'>): string {
  return `CC ${link.controller} · ch ${link.midiChannel + 1}`;
}
