/**
 * Project diff for History > Compare: what changed between a snapshot and the
 * current project, in musical terms rather than JSON paths.
 *
 * Entries are codes plus values; the History panel turns each code into a
 * translated sentence, so this module stays free of UI strings.
 */

import type { Project } from '../model/types';

export type DiffCode =
  | 'projectRenamed'
  | 'tempo'
  | 'swing'
  | 'timeSignature'
  | 'master'
  | 'channelAdded'
  | 'channelRemoved'
  | 'channelRenamed'
  | 'channelInstrument'
  | 'channelLevel'
  | 'channelMuteSolo'
  | 'patternAdded'
  | 'patternRemoved'
  | 'patternRenamed'
  | 'patternNotes'
  | 'patternLength'
  | 'trackAdded'
  | 'trackRemoved'
  | 'trackRenamed'
  | 'patternClipCount'
  | 'patternClipsMoved'
  | 'audioClipCount'
  | 'audioClipsMoved'
  | 'audioClipsProcessed'
  | 'markerCount'
  | 'stripAdded'
  | 'stripRemoved'
  | 'stripEffects'
  | 'stripMix';

export interface DiffEntry {
  code: DiffCode;
  vars: Record<string, string | number>;
}

function byId<T extends { id: string | number }>(items: T[]): Map<string | number, T> {
  return new Map(items.map((item) => [item.id, item]));
}

const round = (value: number, digits = 1) => +value.toFixed(digits);
const db = (gain: number) => (gain > 0 ? round(20 * Math.log10(gain)) : -Infinity);
const noteCount = (notes: Record<string, unknown[]>) =>
  Object.values(notes).reduce((sum, list) => sum + list.length, 0);

/** Changes from `before` (e.g. a snapshot) to `after` (e.g. the current project). */
export function diffProjects(before: Project, after: Project): DiffEntry[] {
  const out: DiffEntry[] = [];
  const add = (code: DiffCode, vars: DiffEntry['vars'] = {}) => out.push({ code, vars });

  if (before.name !== after.name) add('projectRenamed', { from: before.name, to: after.name });
  if (before.bpm !== after.bpm) add('tempo', { from: round(before.bpm, 2), to: round(after.bpm, 2) });
  if (before.swing !== after.swing) {
    add('swing', { from: Math.round(before.swing * 100), to: Math.round(after.swing * 100) });
  }
  if (before.beatsPerBar !== after.beatsPerBar || before.beatUnit !== after.beatUnit) {
    add('timeSignature', {
      from: `${before.beatsPerBar}/${before.beatUnit}`,
      to: `${after.beatsPerBar}/${after.beatUnit}`,
    });
  }
  if (before.masterGain !== after.masterGain) {
    add('master', { from: db(before.masterGain), to: db(after.masterGain) });
  }

  // Channels.
  const oldChannels = byId(before.channels);
  const newChannels = byId(after.channels);
  for (const channel of after.channels) {
    const old = oldChannels.get(channel.id);
    if (!old) {
      add('channelAdded', { name: channel.name });
      continue;
    }
    if (old.name !== channel.name) add('channelRenamed', { from: old.name, to: channel.name });
    if (old.preset !== channel.preset) {
      add('channelInstrument', { name: channel.name, from: old.preset, to: channel.preset });
    }
    if (old.gain !== channel.gain || old.pan !== channel.pan || old.mixer !== channel.mixer) {
      add('channelLevel', { name: channel.name });
    }
    if (old.mute !== channel.mute || old.solo !== channel.solo) add('channelMuteSolo', { name: channel.name });
  }
  for (const channel of before.channels) {
    if (!newChannels.has(channel.id)) add('channelRemoved', { name: channel.name });
  }

  // Patterns.
  const oldPatterns = byId(before.patterns);
  const newPatterns = byId(after.patterns);
  for (const pattern of after.patterns) {
    const old = oldPatterns.get(pattern.id);
    if (!old) {
      add('patternAdded', { name: pattern.name });
      continue;
    }
    if (old.name !== pattern.name) add('patternRenamed', { from: old.name, to: pattern.name });
    if (old.bars !== pattern.bars) add('patternLength', { name: pattern.name, from: old.bars, to: pattern.bars });
    const was = noteCount(old.notes);
    const now = noteCount(pattern.notes);
    if (was !== now || JSON.stringify(old.notes) !== JSON.stringify(pattern.notes)) {
      add('patternNotes', { name: pattern.name, from: was, to: now });
    }
  }
  for (const pattern of before.patterns) {
    if (!newPatterns.has(pattern.id)) add('patternRemoved', { name: pattern.name });
  }

  // Playlist tracks.
  const oldTracks = byId(before.tracks);
  const newTracks = byId(after.tracks);
  for (const track of after.tracks) {
    const old = oldTracks.get(track.id);
    if (!old) add('trackAdded', { name: track.name });
    else if (old.name !== track.name) add('trackRenamed', { from: old.name, to: track.name });
  }
  for (const track of before.tracks) {
    if (!newTracks.has(track.id)) add('trackRemoved', { name: track.name });
  }

  // Pattern clips.
  if (before.clips.length !== after.clips.length) {
    add('patternClipCount', { from: before.clips.length, to: after.clips.length });
  }
  const oldClips = byId(before.clips);
  const movedClips = after.clips.filter((clip) => {
    const old = oldClips.get(clip.id);
    return old && JSON.stringify(old) !== JSON.stringify(clip);
  }).length;
  if (movedClips) add('patternClipsMoved', { count: movedClips });

  // Audio clips.
  const beforeAudio = before.audioClips ?? [];
  const afterAudio = after.audioClips ?? [];
  if (beforeAudio.length !== afterAudio.length) {
    add('audioClipCount', { from: beforeAudio.length, to: afterAudio.length });
  }
  const oldAudio = byId(beforeAudio);
  let movedAudio = 0;
  let processedAudio = 0;
  for (const clip of afterAudio) {
    const old = oldAudio.get(clip.id);
    if (!old) continue;
    if (old.media_ref.hash !== clip.media_ref.hash) processedAudio += 1;
    else if (JSON.stringify(old) !== JSON.stringify(clip)) movedAudio += 1;
  }
  if (movedAudio) add('audioClipsMoved', { count: movedAudio });
  if (processedAudio) add('audioClipsProcessed', { count: processedAudio });

  const markersBefore = before.markers?.length ?? 0;
  const markersAfter = after.markers?.length ?? 0;
  if (markersBefore !== markersAfter) add('markerCount', { from: markersBefore, to: markersAfter });

  // Mixer strips.
  const oldStrips = byId(before.strips);
  const newStrips = byId(after.strips);
  for (const strip of after.strips) {
    const old = oldStrips.get(strip.id);
    if (!old) {
      add('stripAdded', { name: strip.name });
      continue;
    }
    if (old.effects.length !== strip.effects.length || JSON.stringify(old.effects) !== JSON.stringify(strip.effects)) {
      add('stripEffects', { name: strip.name, from: old.effects.length, to: strip.effects.length });
    }
    if (
      old.gain !== strip.gain ||
      old.pan !== strip.pan ||
      old.mute !== strip.mute ||
      old.solo !== strip.solo ||
      old.route !== strip.route ||
      JSON.stringify(old.sends) !== JSON.stringify(strip.sends)
    ) {
      add('stripMix', { name: strip.name });
    }
  }
  for (const strip of before.strips) {
    if (!newStrips.has(strip.id)) add('stripRemoved', { name: strip.name });
  }

  return out;
}
