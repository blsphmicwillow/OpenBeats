#!/usr/bin/env node
/**
 * Session view in the real UI: assign patterns to slots through the slot
 * menu, launch a slot (audio must reach the master), queue another slot and
 * check it starts on the next bar, then stop all clips.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-session.mjs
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
const state = () =>
  page.evaluate(() => {
    const s = window.openbeats.getState();
    return {
      step: s.transport.step,
      playing: s.transport.playing,
      sessionMode: s.transport.sessionMode,
      active: s.session.active.map((a) => a && { ...a, name: s.project.patterns.find((p) => p.id === a.pattern)?.name }),
      queued: s.session.queued,
    };
  });

await page.evaluate(() => window.openbeats.getState().newProject('demo'));
await page.waitForTimeout(400);
const names = await page.evaluate(() => window.openbeats.getState().project.patterns.map((p) => p.name));
await page.getByRole('tab', { name: /Session/ }).click();
await page.locator('.session-view').waitFor({ timeout: 5000 });

// Track 1, scene 1 ← first pattern; track 1, scene 2 ← second; track 2, scene 1 ← second.
const assign = async (label, pattern) => {
  await page.getByRole('gridcell', { name: label }).click();
  await page.getByText(pattern, { exact: true }).last().click();
};
const tracks = await page.evaluate(() => window.openbeats.getState().project.tracks.map((t) => t.name));
await assign(`Empty slot, ${tracks[0]} scene 1`, names[0]);
await assign(`Empty slot, ${tracks[0]} scene 2`, names[1]);
await assign(`Empty slot, ${tracks[1]} scene 1`, names[1]);
check((await page.locator('.session-slot:not(.empty):not(.scene)').count()) === 3, 'three slots are filled from the slot menu');

await page.getByRole('button', { name: 'Launch scene 1' }).click();
await page.waitForTimeout(1500);
let s = await state();
check(s.playing && s.sessionMode, 'launching a scene starts session playback');
check(s.active[0]?.name === names[0] && s.active[1]?.name === names[1], 'both slots of scene 1 play');
// The first read installs the master tap; the second sees what played since.
await page.evaluate(() => window.openbeatsEngine.masterScope());
await page.waitForTimeout(500);
const peak = await page.evaluate(() => {
  const scope = window.openbeatsEngine.masterScope();
  return scope ? scope.left.reduce((m, v) => Math.max(m, Math.abs(v)), 0) : 0;
});
check(peak > 0.01, `audio reaches the master (peak ${peak.toFixed(3)})`);
check((await page.locator('.session-slot.playing').count()) === 2, 'playing slots are highlighted');

// Queue track 1 → scene 2; it must start exactly on a bar line.
// Grid cells run scene by scene: the second "Launch <pattern 2>" is track 1, scene 2.
await page.getByRole('gridcell', { name: `Launch ${names[1]}` }).nth(1).click();
s = await state();
check(s.queued[0] !== undefined && s.queued[0] !== null, 'a launch while playing is queued');
check((await page.locator('.session-slot.queued').count()) >= 1, 'the queued slot blinks');
let switched = null;
for (let i = 0; i < 60 && !switched; i++) {
  await page.waitForTimeout(100);
  s = await state();
  if (s.active[0]?.name === names[1]) switched = s.active[0];
}
check(Boolean(switched) && switched.start % 16 === 0, `the queued slot starts on a bar line (step ${switched?.start})`);
await page.screenshot({ path: process.env.QA_SHOT ?? '/tmp/qa-session.png' });

await page.getByRole('button', { name: /Stop all clips/ }).click();
for (let i = 0; i < 60; i++) {
  await page.waitForTimeout(100);
  s = await state();
  if (s.active.every((a) => !a)) break;
}
check(s.active.every((a) => !a), 'Stop all clips stops every track at the boundary');
await page.evaluate(() => window.openbeats.getState().stop());
check(!(await state()).sessionMode, 'Stop leaves session mode');
check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
process.exit(failures ? 1 : 0);
