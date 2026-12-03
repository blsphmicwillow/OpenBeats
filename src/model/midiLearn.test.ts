import { describe, expect, it } from 'vitest';
import { ccToValue, learnLink, linkFor, linksForCc, normalizeMidiLinks, unlinkTarget, type MidiTarget } from './midiLearn';

const fader: MidiTarget = { kind: 'strip', id: 1, param: 'gain' };
const pan: MidiTarget = { kind: 'channel', id: 'c1', param: 'pan' };

describe('midiLearn', () => {
  it('maps controller values onto each range, with CC 64 dead centre for pan', () => {
    expect(ccToValue(fader, 0)).toBe(0);
    expect(ccToValue(fader, 1)).toBe(1.3);
    expect(ccToValue(pan, 64 / 127)).toBe(0);
    expect(ccToValue(pan, 0)).toBe(-1);
    expect(ccToValue({ kind: 'channel', id: 'c1', param: 'tone' }, 0.5)).toBe(0.5);
  });

  it('keeps one controller per target and one target per controller', () => {
    let links = learnLink([], 21, 0, fader);
    links = learnLink(links, 22, 0, fader);
    expect(links).toEqual([{ controller: 22, midiChannel: 0, target: fader }]);
    links = learnLink(links, 22, 0, pan);
    expect(links).toEqual([{ controller: 22, midiChannel: 0, target: pan }]);
    links = learnLink(links, 22, 1, fader);
    expect(linksForCc(links, 22, 1).map((l) => l.target)).toEqual([fader]);
    expect(linkFor(links, pan)?.controller).toBe(22);
    expect(unlinkTarget(links, pan)).toHaveLength(1);
  });

  it('drops malformed links and links to missing strips or channels', () => {
    const project = { strips: [{ id: 0 }, { id: 1 }], channels: [{ id: 'c1' }] } as never;
    const links = normalizeMidiLinks(
      [
        { controller: 21, midiChannel: 0, target: fader },
        { controller: 22, target: pan },
        { controller: 23, midiChannel: 0, target: { kind: 'strip', id: 9, param: 'gain' } },
        { controller: 200, midiChannel: 0, target: fader },
        { controller: 24, midiChannel: 0, target: { kind: 'channel', id: 'c1', param: 'decay' } },
        'junk',
      ],
      project,
    );
    expect(links).toEqual([
      { controller: 21, midiChannel: 0, target: fader },
      { controller: 22, midiChannel: 0, target: pan },
    ]);
    expect(normalizeMidiLinks(undefined, project)).toEqual([]);
  });
});
