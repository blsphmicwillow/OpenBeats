#!/usr/bin/env node
/**
 * Slicer in the real UI: import a synthetic 4-hit loop as a Playlist clip,
 * open Slice… from its menu, check the transient count, slice, and check the
 * clips that replace it.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-slicer.mjs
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

// A 2 s mono WAV at 120 BPM with hits on beats 1-4 (0, 0.5, 1.0, 1.5 s), the
// third one late by 40 ms so snapping has something to fix.
const added = await page.evaluate(async () => {
  const useApp = window.openbeats;
  const project = structuredClone(useApp.getState().project);
  project.bpm = 120;
  project.clips = [];
  project.audioClips = [];
  useApp.setState((s) => ({ project, transport: { ...s.transport, songMode: true } }));
  useApp.getState().setUI({ tab: 'playlist' });
  const sr = 44100;
  const data = new Float32Array(sr * 2);
  let seed = 3;
  const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647) * 2 - 1;
  for (const t of [0.0, 0.5, 1.04, 1.5]) {
    const start = Math.round(t * sr);
    for (let i = 0; i < sr * 0.1; i++) data[start + i] += 0.8 * rand() * Math.exp(-i / (sr * 0.015));
  }
  const bytes = new ArrayBuffer(44 + data.length * 2);
  const v = new DataView(bytes);
  const str = (o, s) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  str(0, 'RIFF'); v.setUint32(4, 36 + data.length * 2, true); str(8, 'WAVE'); str(12, 'fmt ');
  v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true); v.setUint32(24, sr, true);
  v.setUint32(28, sr * 2, true); v.setUint16(32, 2, true); v.setUint16(34, 16, true); str(36, 'data');
  v.setUint32(40, data.length * 2, true);
  data.forEach((x, i) => v.setInt16(44 + i * 2, Math.max(-1, Math.min(1, x)) * 32767, true));
  return useApp.getState().importAudioClipFiles([new File([bytes], 'loop.wav', { type: 'audio/wav' })], 0, 0);
});
check(added === 1, 'the loop imports as a Playlist audio clip');
await page.waitForTimeout(400);

await page.locator('.audio-clip').first().click({ button: 'right' });
await page.getByText('Slice…', { exact: true }).click();
const dialog = page.getByRole('dialog');
await dialog.getByText('Slicer', { exact: true }).waitFor({ timeout: 5000 });
const count = async () => (await dialog.locator('.tiny-note', { hasText: 'slices' }).innerText()).trim();
check((await count()) === '4 slices', `transients find the four hits (${await count()})`);

await dialog.getByRole('combobox', { name: 'Snap slices to' }).selectOption('4');
await page.screenshot({ path: process.env.QA_SHOT ?? '/tmp/qa-slicer.png' });
await dialog.getByRole('button', { name: 'Slice', exact: true }).click();
await page.waitForTimeout(300);
const clips = await page.evaluate(() =>
  window.openbeats.getState().project.audioClips.map((c) => ({ start: c.start_tick / 120, len: c.length_ticks / 120 })),
);
console.log(`     ${JSON.stringify(clips)}`);
check(clips.length === 4, 'the clip is replaced by four slices');
check(JSON.stringify(clips.map((c) => c.start)) === '[0,4,8,12]', 'snapping puts each slice on a beat, including the late one');
await page.evaluate(() => window.openbeats.getState().undo());
check((await page.evaluate(() => window.openbeats.getState().project.audioClips.length)) === 1, 'one Undo restores the original clip');
check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
process.exit(failures ? 1 : 0);
