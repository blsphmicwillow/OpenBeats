import { describe, expect, it } from 'vitest';
import { demoProject } from './defaults';
import { stemFileName, stemProjects } from './stemExport';

describe('stemProjects', () => {
  it('makes one stem per strip that has channels, each playing only its channels', () => {
    const project = demoProject();
    project.channels[0].solo = true;
    project.strips.find((s) => s.id === 0)!.effects = [{ ...(project.strips[1].effects[0] ?? { id: 'fx', type: 'reverb', bypass: false, params: {} }) } as never];
    const stems = stemProjects(project);
    const used = [...new Set(project.channels.map((c) => c.mixer))].filter((id) => id !== 0);
    expect(stems.map((s) => s.stripId).sort()).toEqual(expect.arrayContaining(used));
    for (const stem of stems.filter((s) => s.stripId !== null)) {
      for (const channel of stem.project.channels) {
        const original = project.channels.find((c) => c.id === channel.id)!;
        expect(channel.mute).toBe(original.mixer !== stem.stripId || original.mute);
        expect(channel.solo).toBe(false);
      }
      expect(stem.project.strips.every((s) => !s.solo)).toBe(true);
      expect(stem.project.strips.find((s) => s.id === stem.stripId)!.mute).toBe(false);
      expect(stem.project.strips.find((s) => s.id === 0)!.effects).toEqual([]);
      expect(stem.project.audioClips).toEqual([]);
    }
    // The input is untouched.
    expect(project.channels[0].solo).toBe(true);
  });

  it('adds an audio-clip stem only when the Playlist has audio clips', () => {
    const project = demoProject();
    project.audioClips = [];
    expect(stemProjects(project).some((s) => s.stripId === null)).toBe(false);
    project.audioClips = [{ id: 'a' } as never];
    const audio = stemProjects(project).find((s) => s.stripId === null)!;
    expect(audio.project.channels.every((c) => c.mute)).toBe(true);
    expect(audio.project.audioClips).toHaveLength(1);
  });

  it('drops other strips’ freezes so muted channels stay silent', () => {
    const project = demoProject();
    const [a, b] = [...new Set(project.channels.map((c) => c.mixer))].filter((id) => id !== 0);
    for (const strip of project.strips) strip.frozen = { sample_id: `s${strip.id}` } as never;
    const stem = stemProjects(project).find((s) => s.stripId === a)!;
    expect(stem.project.strips.find((s) => s.id === a)!.frozen).toBeTruthy();
    if (b !== undefined) expect(stem.project.strips.find((s) => s.id === b)!.frozen).toBeNull();
  });

  it('builds numbered, file-safe names', () => {
    expect(stemFileName(0, 'Drums / Bus')).toBe('01 Drums Bus.wav');
    expect(stemFileName(11, '')).toBe('12 Stem.wav');
  });
});
