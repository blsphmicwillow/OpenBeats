import { describe, expect, it } from 'vitest';
import { demoProject } from '../model/defaults';
import { diffProjects } from './projectDiff';

const codes = (entries: ReturnType<typeof diffProjects>) => entries.map((e) => e.code);

describe('project diff', () => {
  it('finds nothing between identical projects', () => {
    const p = demoProject();
    expect(diffProjects(p, structuredClone(p))).toEqual([]);
  });

  it('reports tempo, channel, pattern and mixer changes in musical terms', () => {
    const before = demoProject();
    const after = structuredClone(before);
    after.bpm = 124;
    after.swing = 0.25;
    after.channels[0].name = 'Big Kick';
    const removed = after.channels.pop()!;
    const pattern = after.patterns[0];
    const lane = Object.keys(pattern.notes)[0];
    pattern.notes[lane] = pattern.notes[lane].slice(1);
    after.strips[1].gain = after.strips[1].gain * 0.5;
    after.strips[1].effects = [];

    const diff = diffProjects(before, after);
    expect(diff).toContainEqual({ code: 'tempo', vars: { from: before.bpm, to: 124 } });
    expect(diff).toContainEqual({ code: 'swing', vars: { from: Math.round(before.swing * 100), to: 25 } });
    expect(diff).toContainEqual({ code: 'channelRenamed', vars: { from: before.channels[0].name, to: 'Big Kick' } });
    expect(diff).toContainEqual({ code: 'channelRemoved', vars: { name: removed.name } });
    const notes = diff.find((e) => e.code === 'patternNotes');
    expect(notes?.vars.to).toBe((notes?.vars.from as number) - 1);
    expect(codes(diff)).toContain('stripMix');
    if (before.strips[1].effects.length) expect(codes(diff)).toContain('stripEffects');
  });

  it('tells a processed audio clip apart from a moved one', () => {
    const base = demoProject();
    const clip = {
      id: 'ac1',
      sample_id: 's',
      media_ref: { path: 'idb://x/a', hash: 'a', mime: 'audio/wav', bytes: 1, name: 'a.wav' },
      start_tick: 0,
      length_ticks: 960,
      gain: 1,
      pan: 0,
      pitch_cents: 0,
      stretch_ratio: 1,
      fade_in: 0,
      fade_out: 0,
      loop_mode: 'off' as const,
      name: 'a.wav',
      track: 0,
    };
    const before = { ...base, audioClips: [clip, { ...clip, id: 'ac2' }] };
    const after = structuredClone(before);
    after.audioClips[0].media_ref = { ...clip.media_ref, hash: 'b' };
    after.audioClips[1].start_tick = 480;
    const diff = diffProjects(before, after);
    expect(diff).toContainEqual({ code: 'audioClipsProcessed', vars: { count: 1 } });
    expect(diff).toContainEqual({ code: 'audioClipsMoved', vars: { count: 1 } });
  });
});
