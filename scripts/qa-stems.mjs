#!/usr/bin/env node
/**
 * Stem export in the real UI: open Export audio, click Export stems, and check
 * the downloaded ZIP holds one WAV per mixer insert that has channels, all the
 * same length.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-stems.mjs
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const browser = await chromium.launch({
  ...(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {}),
  args: ['--autoplay-policy=no-user-gesture-required'],
});
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
await context.addInitScript(() => localStorage.setItem('openbeats.settings.v1', JSON.stringify({ tutorialDone: true })));
const page = await context.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
await page.goto(URL, { waitUntil: 'networkidle' });
await page.waitForTimeout(2500);

let failures = 0;
const check = (ok, what) => {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
};

const expected = await page.evaluate(() => {
  const useApp = window.openbeats;
  const project = structuredClone(useApp.getState().project);
  project.audioClips = [];
  useApp.setState({ project });
  useApp.getState().setUI({ exportOpen: true });
  return new Set(project.channels.map((c) => c.mixer)).size;
});

const [download] = await Promise.all([
  page.waitForEvent('download', { timeout: 120000 }),
  page.getByRole('button', { name: 'Export stems' }).click(),
]);
check(download.suggestedFilename().endsWith('-stems.zip'), `download is named ${download.suggestedFilename()}`);
const stream = await download.createReadStream();
const chunks = [];
for await (const chunk of stream) chunks.push(chunk);
const zip = Buffer.concat(chunks);

// Walk the local headers of the stored ZIP.
const entries = [];
for (let at = 0; zip.readUInt32LE(at) === 0x04034b50; ) {
  const size = zip.readUInt32LE(at + 18);
  const nameLength = zip.readUInt16LE(at + 26);
  const name = zip.subarray(at + 30, at + 30 + nameLength).toString('utf8');
  const data = zip.subarray(at + 30 + nameLength, at + 30 + nameLength + size);
  entries.push({ name, data });
  at += 30 + nameLength + size;
}
check(entries.length === expected, `${entries.length} stems for ${expected} used inserts`);
check(entries.every((e) => e.data.toString('ascii', 0, 4) === 'RIFF' && e.name.endsWith('.wav')), 'every entry is a WAV');
check(new Set(entries.map((e) => e.data.length)).size === 1, 'all stems are the same length');
const loud = entries.filter((e) => {
  const floats = new Float32Array(e.data.buffer.slice(e.data.byteOffset + 44, e.data.byteOffset + e.data.length - ((e.data.length - 44) % 4)));
  return floats.some((v) => Math.abs(v) > 1e-4);
});
check(loud.length > 0, `${loud.length} stems carry audio`);
console.log(entries.map((e) => e.name).join(', '));
check(errors.length === 0, `no page errors${errors.length ? `: ${errors.join(' | ')}` : ''}`);
await browser.close();
process.exit(failures ? 1 : 0);
