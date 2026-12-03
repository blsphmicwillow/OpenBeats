import { encodeFloatWav } from './clipDsp';
import { renderSongToBuffer, renderSongToBufferWithPlugins, type OfflinePluginProcessor } from './export';
import { stemDuckSource, stemFileName, stemProjects } from '../model/stemExport';
import { zipStore } from '../lib/zipStore';
import type { Project } from '../model/types';

/** Pads every stem to the longest so they line up from bar 1 in any DAW. */
export function padChannels(channels: Float32Array[], frames: number): Float32Array[] {
  return channels.map((data) => {
    if (data.length >= frames) return data;
    const out = new Float32Array(frames);
    out.set(data);
    return out;
  });
}

/**
 * Renders one 32-bit float WAV per mixer strip (plus one for audio clips)
 * and packs them into a ZIP. Returns null when there is nothing to export.
 */
export async function renderStemsZip(
  project: Project,
  opts: { sampleRate: number; processPlugin?: OfflinePluginProcessor; onProgress?: (done: number, total: number) => void },
): Promise<{ zip: Uint8Array; count: number } | null> {
  const plans = stemProjects(project);
  if (!plans.length) return null;
  const rendered: { name: string; channels: Float32Array[] }[] = [];
  // A stem mutes the other strips, including the sidechain key, so its duck
  // schedule has to come from the whole song.
  const renderOpts = { sampleRate: opts.sampleRate, duckSource: stemDuckSource(project) };
  for (const [index, plan] of plans.entries()) {
    opts.onProgress?.(index, plans.length);
    const buffer =
      opts.processPlugin && plan.project.strips.some((strip) => strip.clapPlugin)
        ? await renderSongToBufferWithPlugins(plan.project, renderOpts, opts.processPlugin)
        : await renderSongToBuffer(plan.project, renderOpts);
    const channels = Array.from({ length: buffer.numberOfChannels }, (_, c) => buffer.getChannelData(c).slice());
    rendered.push({ name: stemFileName(index, plan.name), channels });
  }
  opts.onProgress?.(plans.length, plans.length);
  const frames = Math.max(...rendered.map((stem) => stem.channels[0]?.length ?? 0));
  const zip = zipStore(
    rendered.map((stem) => ({
      name: stem.name,
      data: new Uint8Array(encodeFloatWav({ sampleRate: opts.sampleRate, channels: padChannels(stem.channels, frames) })),
    })),
  );
  return { zip, count: rendered.length };
}
