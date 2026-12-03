import { describe, expect, it } from 'vitest';
import { blankProject, createStrip } from '../model/defaults';
import { buildGraph } from './engine';

/** Just enough of a BaseAudioContext for buildGraph. */
function fakeContext() {
  const node = () => ({ connect: () => undefined, disconnect: () => undefined });
  const param = (value: number) => ({ value });
  return {
    destination: node(),
    createGain: () => ({ ...node(), gain: param(1) }),
    createStereoPanner: () => ({ ...node(), pan: param(0) }),
    createAnalyser: () => ({ ...node(), fftSize: 2048, smoothingTimeConstant: 0.8 }),
  };
}

describe('buildGraph', () => {
  it('starts each strip at its fader, pan, mute and solo state for offline renders', () => {
    const project = blankProject();
    project.strips = [createStrip(0, 'Master', ''), createStrip(1, 'Kick', ''), createStrip(2, 'Pad', ''), createStrip(3, 'Bass', '')];
    project.strips[1].gain = 0.25;
    project.strips[1].pan = -0.5;
    project.strips[2].mute = true;
    let graph = buildGraph(fakeContext() as never, project);
    expect(graph.strips.get(1)!.fader.gain.value).toBeCloseTo(0.125);
    expect(graph.strips.get(1)!.panner.pan.value).toBe(-0.5);
    expect(graph.strips.get(1)!.mute.gain.value).toBe(1);
    expect(graph.strips.get(2)!.mute.gain.value).toBe(0);

    project.strips[2].mute = false;
    project.strips[3].solo = true;
    graph = buildGraph(fakeContext() as never, project);
    expect(graph.strips.get(1)!.mute.gain.value).toBe(0);
    expect(graph.strips.get(3)!.mute.gain.value).toBe(1);
    expect(graph.strips.get(0)!.mute.gain.value).toBe(1);
  });
});
