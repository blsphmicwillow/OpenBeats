#!/usr/bin/env node
/**
 * Reference A/B in the real UI: open the analyzer, load a loud synthetic WAV
 * as the reference, check both loudness readings and the matching gain, then
 * flip to B while playing (mix silenced, reference running) and back to A.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-reference.mjs
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const browser = await chromium.launch({
  ...(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {}),
  args: ['--autoplay-policy=no-user-gesture-required'],
});
const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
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

// 6 s stereo 1 kHz tone at -6 dBFS: about -6 LUFS, far louder than the demo mix.
function wav() {
  const sr = 44100;
  const frames = sr * 6;
  const buf = Buffer.alloc(44 + frames * 4);
  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + frames * 4, 4);
  buf.write('WAVEfmt ', 8);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(2, 22);
  buf.writeUInt32LE(sr, 24);
  buf.writeUInt32LE(sr * 4, 28);
  buf.writeUInt16LE(4, 32);
  buf.writeUInt16LE(16, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(frames * 4, 40);
  const amp = 10 ** (-6 / 20) * 32767;
  for (let i = 0; i < frames; i++) {
    const v = Math.round(amp * Math.sin((2 * Math.PI * 1000 * i) / sr));
    buf.writeInt16LE(v, 44 + i * 4);
    buf.writeInt16LE(v, 46 + i * 4);
  }
  return buf;
}

await page.evaluate(() => window.openbeats.getState().setUI({ analyzerOpen: true }));
await page.getByRole('button', { name: 'Load reference…' }).waitFor();
await page.locator('.reference-panel input[type=file]').setInputFiles({ name: 'loud-ref.wav', mimeType: 'audio/wav', buffer: wav() });
await page.waitForFunction(() => {
  const r = window.openbeats.getState().reference;
  return r && !r.measuring;
}, null, { timeout: 120000 });
const ref = await page.evaluate(() => window.openbeats.getState().reference);
console.log(`reference ${ref.lufs.toFixed(2)} LUFS, mix ${ref.mixLufs?.toFixed(2)} LUFS`);
check(Math.abs(ref.lufs + 6) < 0.5, 'the reference reads about -6 LUFS');
check(ref.mixLufs !== null && ref.mixLufs < ref.lufs, 'the mix is measured and quieter');
const shown = await page.locator('.reference-match small').textContent();
check(/^\s*-\d+\.\d dB/.test(shown ?? ''), `matching turns the reference down (${shown?.trim()})`);

await page.evaluate(() => window.openbeats.getState().play());
await page.waitForTimeout(800);
await page.getByRole('radio', { name: /B ·/ }).click();
await page.waitForTimeout(400);
const muted = await page.evaluate(() => window.openbeatsEngine.graph?.master.gain.value ?? null);
check(muted !== null && muted < 0.01, `B silences the mix (master ${muted?.toFixed(3)})`);
const playingRef = await page.evaluate(async () => (await import('/src/audio/reference.ts')).referencePlaying());
check(playingRef, 'B plays the reference');

await page.getByRole('radio', { name: /A ·/ }).click();
await page.waitForTimeout(400);
const restored = await page.evaluate(() => [window.openbeatsEngine.graph?.master.gain.value, window.openbeats.getState().project.masterGain]);
check(Math.abs(restored[0] - restored[1]) < 0.02, `A restores the mix (${restored[0].toFixed(3)} of ${restored[1]})`);
check(!(await page.evaluate(async () => (await import('/src/audio/reference.ts')).referencePlaying())), 'A stops the reference');
await page.evaluate(() => window.openbeats.getState().stop());

await page.getByRole('button', { name: 'Remove reference' }).click();
check((await page.evaluate(() => window.openbeats.getState().reference)) === null, 'the reference can be removed');
check(errors.length === 0, `no page errors${errors.length ? `: ${errors.join(' | ')}` : ''}`);
await browser.close();
process.exit(failures ? 1 : 0);
