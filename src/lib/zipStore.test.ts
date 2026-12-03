import { describe, expect, it } from 'vitest';
import { crc32, zipStore } from './zipStore';

const text = (s: string) => new TextEncoder().encode(s);

describe('zipStore', () => {
  it('computes the standard CRC-32', () => {
    expect(crc32(text('hello'))).toBe(0x3610a686);
    expect(crc32(text('The quick brown fox jumps over the lazy dog'))).toBe(0x414fa339);
    expect(crc32(new Uint8Array())).toBe(0);
  });

  it('writes stored entries with a readable central directory', () => {
    const zip = zipStore([
      { name: 'a.txt', data: text('hello') },
      { name: 'stems/b.wav', data: new Uint8Array([1, 2, 3]) },
    ]);
    const view = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
    expect(view.getUint32(0, true)).toBe(0x04034b50);
    // End of central directory: last 22 bytes, no comment.
    const eocd = zip.byteLength - 22;
    expect(view.getUint32(eocd, true)).toBe(0x06054b50);
    expect(view.getUint16(eocd + 10, true)).toBe(2);
    const cdOffset = view.getUint32(eocd + 16, true);
    expect(view.getUint32(cdOffset, true)).toBe(0x02014b50);
    // First entry: stored (method 0), CRC and sizes, then its name and bytes.
    expect(view.getUint16(8, true)).toBe(0);
    expect(view.getUint32(14, true)).toBe(0x3610a686);
    expect(view.getUint32(18, true)).toBe(5);
    expect(new TextDecoder().decode(zip.subarray(30, 35))).toBe('a.txt');
    expect(new TextDecoder().decode(zip.subarray(35, 40))).toBe('hello');
  });
});
