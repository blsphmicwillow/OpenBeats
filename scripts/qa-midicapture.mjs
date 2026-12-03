#!/usr/bin/env node
/**
 * Retrospective MIDI capture: play notes on the computer keyboard with the
 * transport stopped, check the ⟲ button counts them, press it, and check the
 * phrase lands in the current pattern on the selected channel in one undo.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-midicapture.mjs
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const browser = await chromium.launch({
  ...(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {}),
});
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: process.env.QA_SHOT ? 2 : 1 });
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
const noteCount = () =>
  page.evaluate(() => {
    const s = window.openbeats.getState();
    const p = s.project;
    const pattern = p.patterns.find((x) => x.id === p.currentPattern);
    return (pattern?.notes[p.selectedChannel] ?? []).length;
  });

const button = page.locator('.capture-midi');
check(await button.isDisabled(), 'capture button is disabled before anything is played');

const before = await noteCount();
// Play C, D, F on the computer keyboard (typing keys), with gaps between them.
await page.locator('body').click({ position: { x: 5, y: 5 } });
for (const key of ['z', 'x', 'v']) {
  await page.keyboard.down(key);
  await page.waitForTimeout(150);
  await page.keyboard.up(key);
  await page.waitForTimeout(120);
}
const count = await page.evaluate(() => window.openbeats.getState().captureCount);
check(count >= 3, `played notes are remembered (${count})`);
check(!(await button.isDisabled()), 'capture button is enabled');
check(((await page.locator('.capture-count').textContent()) ?? '').trim() === String(count), 'badge shows the count');

await button.click();
await page.waitForTimeout(200);
const after = await noteCount();
check(after - before >= 3, `phrase written into the current pattern (+${after - before})`);
check(await button.isDisabled(), 'buffer clears after capture');
const toast = await page.evaluate(() => window.openbeats.getState().ui.toast ?? '');
check(/Captured/.test(toast), `toast confirms: ${toast}`);

await page.evaluate(() => window.openbeats.getState().undo());
check((await noteCount()) === before, 'one undo removes the capture');

if (process.env.QA_SHOT) await page.screenshot({ path: process.env.QA_SHOT });
check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
process.exit(failures ? 1 : 0);
