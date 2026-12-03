#!/usr/bin/env node
/**
 * Portable projects: import a WAV as an audio clip and another as a channel
 * one-shot, File → Collect & save with media (captures the download), wipe
 * this browser's media store and sample bank, open the .obeatspack, and check
 * both come back. Then open the plain project JSON with the media gone and
 * relink it from a file of the same name.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-bundle.mjs
 */
import { chromium } from 'playwright';
import { readFileSync } from 'node:fs';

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

// Two short sine WAVs made in the page.
await page.evaluate(async () => {
  const wav = (freq, seconds) => {
    const rate = 22050;
    const n = Math.floor(rate * seconds);
    const view = new DataView(new ArrayBuffer(44 + n * 2));
    const text = (o, s) => [...s].forEach((c, i) => view.setUint8(o + i, c.charCodeAt(0)));
    text(0, 'RIFF'); view.setUint32(4, 36 + n * 2, true); text(8, 'WAVE'); text(12, 'fmt ');
    view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
    view.setUint32(24, rate, true); view.setUint32(28, rate * 2, true); view.setUint16(32, 2, true); view.setUint16(34, 16, true);
    text(36, 'data'); view.setUint32(40, n * 2, true);
    for (let i = 0; i < n; i++) view.setInt16(44 + i * 2, Math.sin((2 * Math.PI * freq * i) / rate) * 12000, true);
    return new File([view.buffer], `tone-${freq}.wav`, { type: 'audio/wav' });
  };
  const s = window.openbeats.getState();
  await s.initAudio();
  await s.importAudioClipFiles([wav(220, 0.5)], 0, 0);
  await s.importSampleFiles([wav(440, 0.2)], true);
  window.__relinkFile = wav(220, 0.5);
});
const before = await page.evaluate(() => {
  const p = window.openbeats.getState().project;
  return { clips: p.audioClips.length, hash: p.audioClips[0]?.media_ref.hash, sample: p.channels.find((c) => c.sample)?.sample?.id };
});
check(before.clips === 1 && before.sample, `media in the project (${JSON.stringify(before)})`);

// File → Collect & save with media…
const download = page.waitForEvent('download');
await page.getByRole('button', { name: 'File', exact: true }).click();
await page.getByRole('menuitem', { name: 'Collect & save with media…' }).click();
const file = await download;
const path = await file.path();
check(file.suggestedFilename().endsWith('.obeatspack'), `bundle file ${file.suggestedFilename()}`);
const bytes = readFileSync(path);
check(bytes[0] === 0x50 && bytes[1] === 0x4b, `bundle is a ZIP (${bytes.length} bytes)`);

// Wipe media and the sample bank, then open the bundle.
await page.evaluate(async (hash) => {
  const store = await import('/src/audio/mediaStore.ts');
  await store.deleteSample(hash);
  const lib = await import('/src/audio/sampleLibrary.ts');
  lib.clearSampleLibrary();
  const inst = await import('/src/audio/instruments.ts');
  inst.SAMPLE_BANK.clear();
}, before.hash);
await page.locator('input[type=file][accept*="obeatspack"]').first().setInputFiles(path);
await page.waitForFunction(() => /media files/.test(window.openbeats.getState().ui.toast ?? ''), null, { timeout: 8000 }).catch(() => {});
await page.waitForTimeout(800);
const reopened = await page.evaluate(async (sampleId) => {
  const s = window.openbeats.getState();
  const clip = s.project.audioClips[0];
  const lib = await import('/src/audio/sampleLibrary.ts');
  const inst = await import('/src/audio/instruments.ts');
  const store = await import('/src/audio/mediaStore.ts');
  return {
    toast: s.ui.toast,
    stored: Boolean(await store.getSample(clip.media_ref)),
    decoded: Boolean(lib.getSampleBuffer(clip.sample_id)),
    oneShot: inst.SAMPLE_BANK.has(sampleId),
    missing: s.missingMedia.length,
  };
}, before.sample);
check(/Opened .* with 2 media files/.test(reopened.toast ?? ''), `toast: ${reopened.toast}`);
check(reopened.stored && reopened.decoded, 'audio clip media back in the store and decoded');
check(reopened.oneShot, 'channel one-shot restored');
check(reopened.missing === 0, 'nothing missing');

// Plain project with the media gone → missing → relink by name.
await page.evaluate(async (hash) => {
  const s = window.openbeats.getState();
  const store = await import('/src/audio/mediaStore.ts');
  await store.deleteSample(hash);
  (await import('/src/audio/sampleLibrary.ts')).clearSampleLibrary();
  const doc = JSON.stringify({ format: 'openbeats-project', version: 1, project: s.project });
  await s.openProjectFile(new File([doc], 'plain.obeats', { type: 'application/json' }));
}, before.hash);
await page.waitForFunction(() => window.openbeats.getState().missingMedia.length > 0, null, { timeout: 5000 }).catch(() => {});
check((await page.evaluate(() => window.openbeats.getState().missingMedia.length)) === 1, 'missing media detected');
await page.getByRole('button', { name: 'File', exact: true }).click();
const relinkItem = page.getByRole('menuitem', { name: /Relink missing media \(1\)/ });
check(await relinkItem.isEnabled(), 'Relink menu item shows the count');
await page.keyboard.press('Escape');
const relinked = await page.evaluate(async () => {
  const s = window.openbeats.getState();
  const count = await s.relinkMedia([window.__relinkFile]);
  return { count, left: window.openbeats.getState().missingMedia.length, toast: window.openbeats.getState().ui.toast };
});
check(relinked.count === 1 && relinked.left === 0, `relinked (${JSON.stringify(relinked)})`);

check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
console.log(failures ? `${failures} failure(s)` : 'all ok');
process.exit(failures ? 1 : 0);
