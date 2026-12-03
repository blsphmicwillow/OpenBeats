/**
 * Stem export: one render per mixer strip. Each stem is the whole song with
 * every channel that does not feed that strip muted, solos cleared and the
 * master inserts bypassed, so the stems sum back to the (pre-master) mix.
 * Audio clips on the Playlist go to master directly, so they get a stem of
 * their own.
 */

import type { Project } from './types';

export interface StemPlan {
  /** Mixer strip id, or null for the Playlist's audio clips. */
  stripId: number | null;
  name: string;
  project: Project;
}

export function stemProjects(source: Project): StemPlan[] {
  const used = new Set(source.channels.map((channel) => channel.mixer));
  const plans: StemPlan[] = [];
  const base = (keepStrip: number | null): Project => {
    const project = structuredClone(source);
    project.channels = project.channels.map((channel) => ({
      ...channel,
      solo: false,
      mute: channel.mute || channel.mixer !== keepStrip,
    }));
    project.strips = project.strips.map((strip) => ({
      ...strip,
      solo: false,
      mute: strip.id === keepStrip ? false : strip.mute,
      frozen: strip.id === keepStrip ? strip.frozen : null,
      ...(strip.id === 0 ? { effects: [], clapPlugin: null } : {}),
    }));
    return project;
  };
  for (const strip of source.strips) {
    if (!used.has(strip.id)) continue;
    const project = base(strip.id);
    project.audioClips = [];
    plans.push({ stripId: strip.id, name: strip.name || (strip.id === 0 ? 'Master' : `Insert ${strip.id}`), project });
  }
  if (source.audioClips.length) {
    plans.push({ stripId: null, name: 'Audio clips', project: base(null) });
  }
  return plans;
}

/**
 * The song as the stems hear it. Stem export ignores solos, so the duck
 * schedule must ignore them too: otherwise soloing any channel mutes the key
 * for the schedule and every stem loses its pump.
 */
export function stemDuckSource(source: Project): Project {
  return {
    ...source,
    channels: source.channels.map((channel) => ({ ...channel, solo: false })),
  };
}

export function stemFileName(index: number, name: string): string {
  const safe = name.replace(/[^\w\- ]+/g, ' ').replace(/\s+/g, ' ').trim() || 'Stem';
  return `${String(index + 1).padStart(2, '0')} ${safe}.wav`;
}
