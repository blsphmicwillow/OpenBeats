/**
 * Strip freeze rules, shared by both engines, the store and the mixer UI.
 *
 * A frozen strip plays rendered audio (its channels' notes through its insert
 * chain, before the fader) instead of running those instruments and inserts.
 * Freezes apply in Song mode only; Pattern mode always plays live.
 */
import type { Project, Strip, StripFreeze } from './types';

export type { StripFreeze };

export type FreezeEngine = 'native' | 'web';

/** Why a strip cannot be frozen (v1 freezes only strips that channels feed directly). */
export type FreezeBlocker = 'master' | 'no-channels' | 'is-bus' | 'clap-plugin';

export const MAX_FREEZE_TAIL_SECONDS = 10;

export function freezeBlocker(project: Project, stripId: number): FreezeBlocker | null {
  if (stripId === 0) return 'master';
  const strip = project.strips.find((s) => s.id === stripId);
  if (!strip) return 'no-channels';
  const fedByStrip = project.strips.some(
    (s) => s.id !== stripId && s.id !== 0 && (s.route === stripId || s.sends.some((send) => send.to === stripId)),
  );
  if (fedByStrip) return 'is-bus';
  if (strip.clapPlugin) return 'clap-plugin';
  if (!project.channels.some((c) => c.mixer === stripId)) return 'no-channels';
  return null;
}

/** Sorted-key JSON so equal content always hashes equally. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>)
      .filter(([, v]) => v !== undefined)
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
    return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${canonical(v)}`).join(',')}}`;
  }
  return JSON.stringify(value ?? null);
}

/** FNV-1a 64-bit, hex. Change detection only; no security role. */
function fnv1a64(text: string): string {
  let hash = 0xcbf29ce484222325n;
  const prime = 0x100000001b3n;
  const mask = 0xffffffffffffffffn;
  for (let i = 0; i < text.length; i += 1) {
    hash ^= BigInt(text.charCodeAt(i));
    hash = (hash * prime) & mask;
  }
  return hash.toString(16).padStart(16, '0');
}

/** Everything a strip's freeze render depends on, hashed. */
export function freezeFingerprint(project: Project, stripId: number): string {
  const strip = project.strips.find((s) => s.id === stripId);
  const channels = project.channels.filter((c) => c.mixer === stripId);
  const ids = new Set(channels.map((c) => c.id));
  const patterns = project.patterns
    .map((pattern) => ({
      id: pattern.id,
      bars: pattern.bars,
      notes: Object.fromEntries(Object.entries(pattern.notes).filter(([id, notes]) => ids.has(id) && notes.length)),
    }))
    .filter((pattern) => Object.keys(pattern.notes).length > 0);
  const used = new Set(patterns.map((p) => p.id));
  const clips = project.clips
    .filter((clip) => used.has(clip.pattern))
    .map((clip) => ({ ...clip, trackMute: project.tracks[clip.track]?.mute === true }));
  return fnv1a64(
    canonical({
      bpm: project.bpm,
      swing: project.swing,
      beatsPerBar: project.beatsPerBar,
      beatUnit: project.beatUnit,
      channels: channels.map(({ name: _name, color: _color, unloaded: _unloaded, ...rest }) => rest),
      patterns,
      clips,
      effects: strip?.effects ?? [],
    }),
  );
}

/** Strips whose freeze is in effect: Song mode only. */
export function activeFrozenStrips(project: Project, songMode: boolean): Set<number> {
  if (!songMode) return new Set();
  return new Set(project.strips.filter((s) => s.frozen && s.id !== 0).map((s) => s.id));
}

/** Channels that go quiet because their strip plays frozen audio. */
export function frozenChannelIds(project: Project, songMode: boolean): Set<string> {
  const frozen = activeFrozenStrips(project, songMode);
  return new Set(project.channels.filter((c) => frozen.has(c.mixer)).map((c) => c.id));
}

export function isFreezeStale(project: Project, strip: Strip, engine: FreezeEngine): boolean {
  if (!strip.frozen) return false;
  return strip.frozen.engine !== engine || strip.frozen.fingerprint !== freezeFingerprint(project, strip.id);
}

/** Render tail: 1 s plus the longest reverb or delay decay, capped at 10 s. */
export function freezeTailSeconds(strip: Strip): number {
  let longest = 0;
  for (const fx of strip.effects) {
    if (fx.bypass) continue;
    if (fx.type === 'reverb') {
      // Matches the impulse length built in src/audio/effects.ts.
      longest = Math.max(longest, 0.35 + (fx.params.size ?? 0.5) * 3.6);
    } else if (fx.type === 'delay') {
      const seconds = 0.05 + (fx.params.time ?? 0.32) * 0.7;
      const feedback = Math.min(0.999, Math.max(0.01, fx.params.feedback ?? 0.35));
      // Repeats until the echo falls 60 dB.
      longest = Math.max(longest, seconds * Math.ceil(Math.log(0.001) / Math.log(feedback)));
    }
  }
  return Math.min(MAX_FREEZE_TAIL_SECONDS, 1 + longest);
}

/**
 * The project a freeze renders: only the strip's channels sound, and the strip
 * goes straight to master at unity with no sends or automation. Inserts stay.
 */
export function freezeRenderProject(project: Project, stripId: number): Project {
  const copy = structuredClone(project);
  copy.channels = copy.channels.map((c) => ({ ...c, mute: c.mixer !== stripId || c.mute, solo: false }));
  copy.strips = copy.strips.map((s) =>
    s.id === stripId
      ? {
          ...s,
          gain: 1,
          pan: 0,
          mute: false,
          solo: false,
          route: 0,
          sends: [],
          automation: s.automation.map((lane) => ({ ...lane, points: [] })),
          frozen: null,
        }
      : { ...s, solo: false },
  );
  copy.loop = false;
  return copy;
}
