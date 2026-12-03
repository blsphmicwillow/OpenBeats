import { describe, expect, it } from 'vitest';
import { deflateRawSync } from 'node:zlib';
import { blankProject } from '../model/defaults';
import type { MediaRef } from '../model/audioClip';
import { buildBundle, matchRelinks, openBundle, projectMediaRefs } from './projectBundle';
import { isZip, readZip } from './zipRead';
import { crc32, zipStore } from './zipStore';

const ref = (hash: string, name: string): MediaRef => ({ path: `idb://openbeats-media/${hash}`, hash, mime: 'audio/wav', bytes: 4, name });

describe('zip reader', () => {
  it('reads what zipStore writes', async () => {
    const zip = zipStore([
      { name: 'a.txt', data: new TextEncoder().encode('hello') },
      { name: 'dir/b.bin', data: new Uint8Array([1, 2, 3]) },
    ]);
    expect(isZip(zip)).toBe(true);
    const files = await readZip(zip);
    expect(files.map((f) => f.name)).toEqual(['a.txt', 'dir/b.bin']);
    expect(new TextDecoder().decode(files[0].data)).toBe('hello');
    expect([...files[1].data]).toEqual([1, 2, 3]);
  });

  it('inflates deflated entries', async () => {
    // Hand-built single-entry ZIP with method 8.
    const text = new TextEncoder().encode('deflate me '.repeat(20));
    const packed = new Uint8Array(deflateRawSync(text));
    const name = new TextEncoder().encode('x.txt');
    const local = new Uint8Array(30 + name.length + packed.length);
    const lv = new DataView(local.buffer);
    lv.setUint32(0, 0x04034b50, true);
    lv.setUint16(8, 8, true);
    lv.setUint32(14, crc32(text), true);
    lv.setUint32(18, packed.length, true);
    lv.setUint32(22, text.length, true);
    lv.setUint16(26, name.length, true);
    local.set(name, 30);
    local.set(packed, 30 + name.length);
    const central = new Uint8Array(46 + name.length);
    const cv = new DataView(central.buffer);
    cv.setUint32(0, 0x02014b50, true);
    cv.setUint16(10, 8, true);
    cv.setUint32(20, packed.length, true);
    cv.setUint32(24, text.length, true);
    cv.setUint16(28, name.length, true);
    cv.setUint32(42, 0, true);
    central.set(name, 46);
    const end = new Uint8Array(22);
    const ev = new DataView(end.buffer);
    ev.setUint32(0, 0x06054b50, true);
    ev.setUint16(8, 1, true);
    ev.setUint16(10, 1, true);
    ev.setUint32(12, central.length, true);
    ev.setUint32(16, local.length, true);
    const zip = new Uint8Array(local.length + central.length + end.length);
    zip.set(local, 0);
    zip.set(central, local.length);
    zip.set(end, local.length + central.length);
    const [file] = await readZip(zip);
    expect(new TextDecoder().decode(file.data)).toBe('deflate me '.repeat(20));
  });

  it('rejects things that are not ZIPs', async () => {
    await expect(readZip(new Uint8Array(40))).rejects.toThrow(/not a ZIP/);
  });
});

describe('project bundles', () => {
  it('collects media and channel samples and opens them again', async () => {
    const project = blankProject();
    const media = ref('a'.repeat(64), 'loop.wav');
    project.audioClips = [
      { id: 'ac1', sample_id: 's1', media_ref: media } as never,
      { id: 'ac2', sample_id: 's1', media_ref: media } as never,
    ];
    project.channels[0].sample = { id: 'smp1', name: 'kick.wav', root: 60 };
    expect(projectMediaRefs(project)).toHaveLength(1);
    const built = await buildBundle(project, {
      media: async () => new Uint8Array([9, 8, 7, 6]).buffer,
      sample: () => ({ sampleRate: 44100, channels: [new Float32Array([0, 0.5, -0.5])] }),
    });
    expect(built).toMatchObject({ media: 1, samples: 1, missing: [] });
    const opened = await openBundle(built.zip);
    expect((opened.project as { name: string }).name).toBe(project.name);
    expect(opened.media).toHaveLength(1);
    expect(opened.media[0]).toMatchObject({ hash: media.hash, name: 'loop.wav' });
    expect([...new Uint8Array(opened.media[0].bytes)]).toEqual([9, 8, 7, 6]);
    expect(opened.samples[0]).toMatchObject({ id: 'smp1', name: 'kick.wav' });
    // 44-byte header + 3 float frames.
    expect(opened.samples[0].bytes.byteLength).toBe(44 + 12);
  });

  it('lists what it could not collect', async () => {
    const project = blankProject();
    project.audioClips = [{ id: 'ac1', sample_id: 's1', media_ref: ref('b'.repeat(64), 'gone.wav') } as never];
    project.channels[0].sample = { id: 'smp1', name: 'kick.wav', root: 60 };
    const built = await buildBundle(project, { media: async () => null, sample: () => null });
    expect(built.missing).toEqual(['gone.wav', 'kick.wav']);
    expect(built.media).toBe(0);
  });

  it('refuses a ZIP that is not a bundle', async () => {
    await expect(openBundle(zipStore([{ name: 'x', data: new Uint8Array(1) }]))).rejects.toThrow(/not an OpenBeats/);
  });

  it('matches relink files by name, ignoring folders and case', () => {
    const missing = [ref('c'.repeat(64), 'Drums/Loop A.WAV'), ref('d'.repeat(64), 'vox.wav')];
    const matches = matchRelinks(missing, [{ name: 'loop a.wav' }, { name: 'other.wav' }]);
    expect([...matches.keys()]).toEqual(['c'.repeat(64)]);
  });
});
