import { describe, expect, it } from 'vitest';
import { audioTakeEdge } from './store';

const t = (playing: boolean, record: boolean, recordAudio: boolean) => ({ playing, record, recordAudio });

describe('audioTakeEdge', () => {
  it('starts when Record, the audio arm and the transport are all on', () => {
    expect(audioTakeEdge(t(false, true, true), t(true, true, true))).toBe('start');
    expect(audioTakeEdge(t(true, false, true), t(true, true, true))).toBe('start');
    expect(audioTakeEdge(t(true, true, false), t(true, true, true))).toBe('start');
  });

  it('stops when any of them turns off', () => {
    expect(audioTakeEdge(t(true, true, true), t(false, true, true))).toBe('stop');
    expect(audioTakeEdge(t(true, true, true), t(true, false, true))).toBe('stop');
    expect(audioTakeEdge(t(true, true, true), t(true, true, false))).toBe('stop');
  });

  it('ignores changes that leave the take as it is', () => {
    expect(audioTakeEdge(t(true, true, true), t(true, true, true))).toBeNull();
    expect(audioTakeEdge(t(false, true, true), t(false, false, true))).toBeNull();
    expect(audioTakeEdge(t(true, true, false), t(false, true, false))).toBeNull();
  });
});
