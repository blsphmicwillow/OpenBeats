/**
 * Portable projects ("Collect & Save"): one .obeatspack file holding the
 * project and every piece of media it uses, so it opens complete on another
 * computer. It is a plain ZIP:
 *
 *   manifest.json            what is inside
 *   project.json             the same document a .obeats file holds
 *   media/<hash>.<ext>       audio-clip and frozen-strip media, by SHA-256
 *   samples/<id>.wav         one-shot samples loaded on channels
 */
import type { ClipAudio } from '../audio/clipDsp';
import { encodeFloatWav } from '../audio/clipDsp';
import type { MediaRef } from '../model/audioClip';
import type { Project } from '../model/types';
import { readZip } from './zipRead';
import { zipStore, type ZipEntry } from './zipStore';

export const BUNDLE_EXTENSION = 'obeatspack';

export interface BundleManifest {
  format: 'openbeats-bundle';
  version: 1;
  media: { file: string; hash: string; name: string; mime: string }[];
  samples: { file: string; id: string; name: string }[];
}

export interface BundleSources {
  /** Bytes for stored media, or null when they are gone. */
  media(ref: MediaRef): Promise<ArrayBuffer | null>;
  /** Decoded audio of a channel one-shot, or null when it is not loaded. */
  sample(id: string): ClipAudio | null;
}

export interface BuiltBundle {
  zip: Uint8Array;
  media: number;
  samples: number;
  /** Names of media or samples that could not be collected. */
  missing: string[];
}

function extension(ref: Pick<MediaRef, 'name' | 'mime'>): string {
  const fromName = /\.([a-z0-9]{2,5})$/i.exec(ref.name)?.[1];
  if (fromName) return fromName.toLowerCase();
  const fromMime = /audio\/(x-)?([a-z0-9]+)/i.exec(ref.mime)?.[2];
  return fromMime ? fromMime.toLowerCase().replace('mpeg', 'mp3') : 'bin';
}

/** Every media reference the project uses: audio clips and frozen strips. */
export function projectMediaRefs(project: Project): MediaRef[] {
  const refs = new Map<string, MediaRef>();
  for (const clip of project.audioClips) if (clip.media_ref?.hash) refs.set(clip.media_ref.hash, clip.media_ref);
  for (const strip of project.strips) if (strip.frozen?.media_ref?.hash) refs.set(strip.frozen.media_ref.hash, strip.frozen.media_ref);
  return [...refs.values()];
}

export async function buildBundle(project: Project, sources: BundleSources): Promise<BuiltBundle> {
  const encoder = new TextEncoder();
  const manifest: BundleManifest = { format: 'openbeats-bundle', version: 1, media: [], samples: [] };
  const entries: ZipEntry[] = [];
  const missing: string[] = [];
  for (const ref of projectMediaRefs(project)) {
    const bytes = await sources.media(ref);
    if (!bytes) {
      missing.push(ref.name || ref.hash.slice(0, 12));
      continue;
    }
    const file = `media/${ref.hash}.${extension(ref)}`;
    manifest.media.push({ file, hash: ref.hash, name: ref.name, mime: ref.mime });
    entries.push({ name: file, data: new Uint8Array(bytes) });
  }
  const seen = new Set<string>();
  for (const channel of project.channels) {
    const sample = channel.sample;
    if (!sample || seen.has(sample.id)) continue;
    seen.add(sample.id);
    const audio = sources.sample(sample.id);
    if (!audio) {
      missing.push(sample.name);
      continue;
    }
    const file = `samples/${sample.id}.wav`;
    manifest.samples.push({ file, id: sample.id, name: sample.name });
    entries.push({ name: file, data: new Uint8Array(encodeFloatWav(audio)) });
  }
  const doc = { format: 'openbeats-project', version: 1, project };
  entries.unshift(
    { name: 'manifest.json', data: encoder.encode(JSON.stringify(manifest, null, 2)) },
    { name: 'project.json', data: encoder.encode(JSON.stringify(doc)) },
  );
  return { zip: zipStore(entries), media: manifest.media.length, samples: manifest.samples.length, missing };
}

export interface OpenedBundle {
  /** The raw project document (normalize it before use). */
  project: unknown;
  media: { hash: string; name: string; mime: string; bytes: ArrayBuffer }[];
  samples: { id: string; name: string; bytes: ArrayBuffer }[];
}

function toBuffer(data: Uint8Array): ArrayBuffer {
  return data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength) as ArrayBuffer;
}

export async function openBundle(bytes: Uint8Array): Promise<OpenedBundle> {
  const files = new Map((await readZip(bytes)).map((f) => [f.name, f.data]));
  const decoder = new TextDecoder();
  const manifestBytes = files.get('manifest.json');
  const projectBytes = files.get('project.json');
  if (!manifestBytes || !projectBytes) throw new Error('this is not an OpenBeats project bundle');
  const manifest = JSON.parse(decoder.decode(manifestBytes)) as BundleManifest;
  if (manifest.format !== 'openbeats-bundle') throw new Error('this is not an OpenBeats project bundle');
  const parsed = JSON.parse(decoder.decode(projectBytes));
  const media = (manifest.media ?? []).flatMap((entry) => {
    const data = files.get(entry.file);
    return data ? [{ hash: entry.hash, name: entry.name, mime: entry.mime, bytes: toBuffer(data) }] : [];
  });
  const samples = (manifest.samples ?? []).flatMap((entry) => {
    const data = files.get(entry.file);
    return data ? [{ id: entry.id, name: entry.name, bytes: toBuffer(data) }] : [];
  });
  return { project: parsed.project ?? parsed, media, samples };
}

/**
 * Relink: pairs missing media with chosen files by file name (ignoring case
 * and folders), so a moved sample folder can be pointed at once.
 */
export function matchRelinks<F extends { name: string }>(missing: MediaRef[], files: F[]): Map<string, F> {
  const byName = new Map(files.map((f) => [f.name.split(/[\\/]/).pop()!.toLowerCase(), f]));
  const out = new Map<string, F>();
  for (const ref of missing) {
    const file = byName.get((ref.name.split(/[\\/]/).pop() ?? '').toLowerCase());
    if (file) out.set(ref.hash, file);
  }
  return out;
}
