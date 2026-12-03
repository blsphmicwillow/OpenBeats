import { describe, expect, it } from 'vitest';
import { blankProject, createEffect, createPattern, note } from './defaults';
import type { Project, Strip } from './types';
import {
  activeFrozenStrips,
  freezeBlocker,
  freezeFingerprint,
  freezeRenderProject,
  freezeTailSeconds,
  frozenChannelIds,
  isFreezeStale,
  type StripFreeze,
} from './freeze';
import { normalizeProject } from '../store';

/** Kick (strip 1) and snare (strip 2) with notes in two patterns and a clip each. */
function song(): Project {
  const p = blankProject();
  const kick = p.channels[0];
  const snare = p.channels[1];
  const first = p.patterns[0];
  first.notes[kick.id] = [note(36, 0), note(36, 4)];
  const other = createPattern('Snares', '#888', 1);
  other.notes[snare.id] = [note(38, 4)];
  p.patterns.push(other);
  p.clips = [
    { id: 'c1', pattern: first.id, track: 0, start: 0, len: 32 },
    { id: 'c2', pattern: other.id, track: 1, start: 0, len: 16 },
  ];
  p.strips[1].effects = [createEffect('eq3')];
  return p;
}

const clone = (p: Project): Project => structuredClone(p);

const FREEZE: StripFreeze = {
  media_ref: { path: 'x', hash: 'h', mime: 'audio/wav', bytes: 1, name: 'k.wav' },
  sample_id: 's',
  engine: 'native',
  fingerprint: '',
  frozen_at: 1,
};

describe('freezeFingerprint', () => {
  it('changes on note, preset, channel param, channel mute, insert param, tempo, swing and arrangement edits', () => {
    const base = song();
    const before = freezeFingerprint(base, 1);
    const kick = base.channels[0].id;
    const edits: Array<(p: Project) => void> = [
      (p) => p.patterns[0].notes[kick].push(note(36, 8)),
      (p) => (p.channels[0].preset = 'snare'),
      (p) => (p.channels[0].tone = 0.1),
      (p) => (p.channels[0].mute = true),
      (p) => (p.strips[1].effects[0].params.low = 5),
      (p) => (p.bpm = 128),
      (p) => (p.swing = 0.3),
      (p) => (p.clips[0].start = 16),
    ];
    for (const edit of edits) {
      const p = clone(base);
      edit(p);
      expect(freezeFingerprint(p, 1)).not.toBe(before);
    }
  });

  it('ignores strip fader, pan, strip mute/solo, sends, other strips and unrelated patterns', () => {
    const base = song();
    const before = freezeFingerprint(base, 1);
    const edits: Array<(p: Project) => void> = [
      (p) => (p.strips[1].gain = 0.2),
      (p) => (p.strips[1].pan = -1),
      (p) => (p.strips[1].mute = true),
      (p) => (p.strips[1].solo = true),
      (p) => (p.strips[1].sends = [{ to: 3, amount: 0.5 }]),
      (p) => (p.strips[2].effects = [createEffect('reverb')]),
      (p) => p.patterns[1].notes[p.channels[1].id].push(note(38, 12)),
      (p) => (p.clips[1].start = 32),
    ];
    for (const edit of edits) {
      const p = clone(base);
      edit(p);
      expect(freezeFingerprint(p, 1)).toBe(before);
    }
  });
});

describe('freezeBlocker', () => {
  it('blocks master, bus, CLAP and channel-less strips', () => {
    const p = song();
    expect(freezeBlocker(p, 0)).toBe('master');
    expect(freezeBlocker(p, 1)).toBeNull();
    p.strips[2].route = 6;
    expect(freezeBlocker(p, 6)).toBe('is-bus');
    p.strips[3].sends = [{ to: 7, amount: 0.4 }];
    p.channels.push({ ...p.channels[0], id: 'ch-x', mixer: 7 });
    expect(freezeBlocker(p, 7)).toBe('is-bus');
    p.strips[4].clapPlugin = { id: 'gain', name: 'Gain', vendor: 'x' };
    expect(freezeBlocker(p, 4)).toBe('clap-plugin');
    expect(freezeBlocker(p, 8)).toBe('no-channels');
  });
});

describe('active freezes', () => {
  it('pattern mode has no active freezes', () => {
    const p = song();
    p.strips[1].frozen = FREEZE;
    expect(activeFrozenStrips(p, false).size).toBe(0);
    expect(frozenChannelIds(p, false).size).toBe(0);
    expect([...activeFrozenStrips(p, true)]).toEqual([1]);
    expect([...frozenChannelIds(p, true)]).toEqual([p.channels[0].id]);
  });

  it('stale when the engine differs', () => {
    const p = song();
    const strip: Strip = { ...p.strips[1], frozen: { ...FREEZE, fingerprint: freezeFingerprint(p, 1) } };
    p.strips[1] = strip;
    expect(isFreezeStale(p, strip, 'native')).toBe(false);
    expect(isFreezeStale(p, strip, 'web')).toBe(true);
    p.bpm = 90;
    expect(isFreezeStale(p, strip, 'native')).toBe(true);
  });
});

describe('freezeTailSeconds', () => {
  it('is 1 s plus effect decay, capped at 10', () => {
    const strip = song().strips[1];
    expect(freezeTailSeconds({ ...strip, effects: [] })).toBe(1);
    const reverb = createEffect('reverb');
    reverb.params.size = 1;
    expect(freezeTailSeconds({ ...strip, effects: [reverb] })).toBeCloseTo(1 + 0.35 + 3.6);
    const delay = createEffect('delay');
    delay.params.feedback = 0.99;
    delay.params.time = 1;
    expect(freezeTailSeconds({ ...strip, effects: [reverb, delay] })).toBe(10);
    expect(freezeTailSeconds({ ...strip, effects: [{ ...reverb, bypass: true }] })).toBe(1);
  });
});

describe('freezeRenderProject', () => {
  it('isolates the strip', () => {
    const p = song();
    p.strips[1] = {
      ...p.strips[1],
      gain: 0.3,
      pan: 0.5,
      mute: true,
      solo: true,
      route: 5,
      sends: [{ to: 3, amount: 1 }],
      automation: [{ target: 'volume', points: [{ id: 'a', step: 0, value: 1 }] }],
    };
    p.loop = true;
    const before = JSON.stringify(p);
    const r = freezeRenderProject(p, 1);
    expect(JSON.stringify(p)).toBe(before);
    expect(r.channels.filter((c) => !c.mute).map((c) => c.id)).toEqual([p.channels[0].id]);
    expect(r.channels.some((c) => c.solo)).toBe(false);
    expect(r.strips[1]).toMatchObject({ gain: 1, pan: 0, mute: false, solo: false, sends: [], route: 0 });
    expect(r.strips[1].automation.every((lane) => lane.points.length === 0)).toBe(true);
    expect(r.strips[1].effects).toEqual(p.strips[1].effects);
    expect(r.strips.some((s) => s.solo)).toBe(false);
    expect(r.loop).toBe(false);
  });
});

describe('normalizeProject', () => {
  it('fills frozen null and mixerFolders []', () => {
    const old = JSON.parse(JSON.stringify(song()));
    for (const s of old.strips) delete s.frozen;
    delete old.mixerFolders;
    const p = normalizeProject(old);
    expect(p.mixerFolders).toEqual([]);
    expect(p.strips.every((s) => s.frozen === null)).toBe(true);
  });
});
