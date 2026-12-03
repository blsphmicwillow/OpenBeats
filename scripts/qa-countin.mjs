#!/usr/bin/env node
/**
 * Recording count-in: choose "1 bar" in Settings → Audio, arm MIDI record,
 * press Play, and check the countdown badge runs 4 → 1 before playback
 * starts. Then check Play during a count-in cancels it.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-countin.mjs
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const browser = await chromium.launch({
  ...(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {}),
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
const state = () => page.evaluate(() => {
  const s = window.openbeats.getState();
  const badge = document.querySelector('.count-in');
  return { countIn: s.transport.countIn, playing: s.transport.playing, badge: badge ? Number(badge.textContent) : null };
});

// Settings → Audio → Recording count-in: 1 bar.
await page.evaluate(() => window.openbeats.getState().setUI({ settingsOpen: true }));
await page.getByRole('tab', { name: 'Audio' }).click();
await page.getByLabel('Recording count-in').selectOption('1');
check((await page.evaluate(() => window.openbeats.getState().settings.countInBars)) === 1, 'setting saved as 1 bar');
await page.keyboard.press('Escape');

await page.evaluate(() => {
  const s = window.openbeats.getState();
  s.setBpm(120);
  if (!s.transport.record) s.toggleRecord();
});

await page.getByRole('button', { name: 'Play', exact: true }).click();
const seen = new Set();
const t0 = Date.now();
let startedAt = null;
while (Date.now() - t0 < 4000) {
  const st = await state();
  if (st.countIn !== null) {
    seen.add(st.countIn);
    // React may lag the store by one render.
    if (st.badge !== null && st.badge !== st.countIn && st.badge !== st.countIn + 1) seen.add('badge-mismatch');
  }
  if (st.playing) {
    startedAt = Date.now() - t0;
    break;
  }
  await page.waitForTimeout(40);
}
console.log('count-in values seen:', [...seen].join(','), 'playback after', startedAt, 'ms');
check([4, 3, 2, 1].every((n) => seen.has(n)) && !seen.has('badge-mismatch'), 'badge counted 4, 3, 2, 1');
check(startedAt !== null && startedAt > 1700 && startedAt < 2800, 'playback started after one bar at 120 BPM (~2 s)');
check((await page.locator('.count-in').count()) === 0, 'badge hidden once playing');

await page.evaluate(() => window.openbeats.getState().stop());
await page.waitForTimeout(200);
await page.getByRole('button', { name: 'Play', exact: true }).click();
await page.waitForTimeout(500);
check((await state()).countIn !== null, 'second take counts in again');
await page.getByRole('button', { name: 'Play', exact: true }).click();
await page.waitForTimeout(2500);
const after = await state();
check(after.countIn === null && !after.playing, 'Play during the count-in cancels it');

check(errors.length === 0, `no page errors${errors.length ? ': ' + errors.join(' | ') : ''}`);
await browser.close();
process.exit(failures ? 1 : 0);
