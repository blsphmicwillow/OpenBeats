/**
 * Live Web Audio playback for frozen mixer strips.
 *
 * Each frozen strip plays one decoded buffer into its strip input, starting at
 * the song position. The buffer is already post-insert and pre-fader, so the
 * live fader, pan, mute, solo, sends and routing still apply.
 */
import { activeFrozenStrips } from '../model/freeze';
import type { Project } from '../model/types';
import { engine } from './engine';
import { getSampleBuffer } from './sampleLibrary';

interface FrozenSource {
  stripId: number;
  sampleId: string;
  source: AudioBufferSourceNode;
}

let sources: FrozenSource[] = [];
let retiring: FrozenSource[] = [];
let lastStep: number | null = null;
let signature = '';

/**
 * A frozen source only keeps playing while the transport advances one step at
 * a time. A loop wrap, a seek or the first step restarts it at the new offset.
 */
export function planFrozenStart(step: number, last: number | null): 'continue' | 'restart' {
  return last !== null && step === last + 1 ? 'continue' : 'restart';
}

/**
 * Starts or keeps frozen buffers in time for one step. Call once per scheduled
 * step, before its note events, with the same `when` used for those events.
 */
export function advanceFrozen(
  ctx: BaseAudioContext,
  project: Project,
  step: number,
  when: number,
  stepSec: number,
): void {
  const entries = [...activeFrozenStrips(project, true)].flatMap((stripId) => {
    const strip = project.strips.find((candidate) => candidate.id === stripId);
    if (!strip?.frozen) return [];
    const buffer = getSampleBuffer(strip.frozen.sample_id);
    if (!buffer) return [];
    return [{ stripId, sampleId: strip.frozen.sample_id, buffer }];
  });
  const nextSignature = entries.map((entry) => `${entry.stripId}:${entry.sampleId}`).join('|');
  const plan = planFrozenStart(step, lastStep);

  if (plan === 'continue' && nextSignature === signature && sources.length > 0) {
    lastStep = step;
    return;
  }

  // A loop wrap is scheduled one lookahead window before the boundary. Stop
  // the old buffer at the new start time, not now, so the last step of the
  // loop is not cut short.
  if (sources.length && plan === 'restart') stopFrozenAt(when);
  else stopFrozen();
  lastStep = step;
  signature = nextSignature;
  if (!entries.length) return;

  for (const entry of entries) {
    const input = engine.stripInput(entry.stripId);
    if (!input) continue;
    const offset = Math.max(0, step * stepSec);
    if (offset >= entry.buffer.duration) continue;
    const source = ctx.createBufferSource();
    source.buffer = entry.buffer;
    source.connect(input);
    try {
      source.start(when, offset);
    } catch {
      source.disconnect();
      continue;
    }
    sources.push({ stripId: entry.stripId, sampleId: entry.sampleId, source });
  }
}

/** Stops the current frozen sources at a future context time. */
function stopFrozenAt(when: number): void {
  for (const entry of sources) {
    let scheduled = true;
    try {
      entry.source.stop(when);
    } catch {
      scheduled = false;
      try {
        entry.source.disconnect();
      } catch {
        /* already disconnected */
      }
    }
    if (!scheduled) continue;
    entry.source.onended = () => {
      try {
        entry.source.disconnect();
      } catch {
        /* already disconnected */
      }
      retiring = retiring.filter((item) => item !== entry);
    };
    retiring.push(entry);
  }
  sources = [];
  signature = '';
  lastStep = null;
}

/** Stops every frozen source; safe to call when nothing is playing. */
export function stopFrozen(): void {
  for (const entry of [...sources, ...retiring]) {
    try {
      entry.source.stop();
    } catch {
      /* already stopped */
    }
    try {
      entry.source.disconnect();
    } catch {
      /* already disconnected */
    }
  }
  sources = [];
  retiring = [];
  signature = '';
  lastStep = null;
}
