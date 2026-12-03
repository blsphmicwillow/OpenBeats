import { describe, expect, it } from 'vitest';
import { duckTimes } from './export';
import { songEvents, stepsToSeconds } from './sequencer';
import { demoProject } from '../model/defaults';
import { stemDuckSource, stemProjects } from '../model/stemExport';

describe('stem sidechain schedule', () => {
  it('takes duck triggers from the whole song, not from the muted stem', () => {
    const project = demoProject();
    const kick = project.strips.find((strip) => strip.id === 1)!;
    const bass = project.strips.find((strip) => strip.id === 6)!;
    bass.sidechain = { from: kick.id, amount: 0.8 };
    const stepSec = stepsToSeconds(1, project.bpm);

    const fromSong = duckTimes(project, bass, songEvents(project), stepSec);
    expect(fromSong.length).toBeGreaterThan(0);

    const stem = stemProjects(project).find((plan) => plan.stripId === bass.id)!;
    expect(stem.project.channels.find((channel) => channel.mixer === kick.id)!.mute).toBe(true);
    // Deriving from the stem mutes the key, which is how stems used to lose
    // every pump; the renderer now passes the whole song as the duck source.
    expect(duckTimes(stem.project, bass, songEvents(stem.project), stepSec)).toHaveLength(0);
  });

  it('schedules no ducks for a frozen key, matching the mix', () => {
    const project = demoProject();
    const kick = project.strips.find((strip) => strip.id === 1)!;
    const bass = project.strips.find((strip) => strip.id === 6)!;
    bass.sidechain = { from: kick.id, amount: 0.8 };
    const stepSec = stepsToSeconds(1, project.bpm);
    expect(duckTimes(project, bass, songEvents(project), stepSec).length).toBeGreaterThan(0);

    kick.frozen = { sample_id: 'kick-freeze' } as never;
    expect(duckTimes(project, bass, songEvents(project), stepSec)).toHaveLength(0);
  });

  it('keeps ducking while another channel is soloed, because stems ignore solos', () => {
    const project = demoProject();
    const kick = project.strips.find((strip) => strip.id === 1)!;
    const bass = project.strips.find((strip) => strip.id === 6)!;
    bass.sidechain = { from: kick.id, amount: 0.8 };
    project.channels.find((channel) => channel.mixer === 7)!.solo = true;
    const stepSec = stepsToSeconds(1, project.bpm);

    // The live mix follows the solo, so the muted key schedules no ducks.
    expect(duckTimes(project, bass, songEvents(project), stepSec)).toHaveLength(0);
    // Stems ignore solos, so their schedule must still find the key.
    const source = stemDuckSource(project);
    expect(duckTimes(source, bass, songEvents(source), stepSec).length).toBeGreaterThan(0);
  });
});
