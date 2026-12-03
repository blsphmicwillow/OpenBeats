#!/usr/bin/env node
/**
 * Master analyzer in the real UI: open it from the master meter, play the demo
 * song, and expect live loudness, peaks and a drawn spectrum and stereo field.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-analyzer.mjs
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

// The app's own store (exposed in dev builds).
await page.evaluate(() => window.openbeats.getState().newProject('demo'));
await page.waitForTimeout(500);
await page.getByRole('button', { name: 'Master analyzer' }).click();
const panel = page.getByRole('dialog', { name: 'Master analyzer' });
check(await panel.waitFor({ timeout: 5000 }).then(() => true, () => false), 'the master meter opens the analyzer');

const painted = () =>
  page.evaluate(() => {
    const c = document.querySelector('.analyzer-canvas');
    const data = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
    let lit = 0;
    for (let i = 3; i < data.length; i += 4) if (data[i] > 0) lit++;
    return lit;
  });

await page.evaluate(() => window.openbeats.getState().play(0));
await page.waitForTimeout(3500);
const stat = async (label) => (await panel.locator('div', { has: page.locator(`dt:text-is("${label}")`) }).locator('dd').innerText()).trim();
const momentary = await stat('Momentary');
const integrated = await stat('Integrated');
const peak = await stat('Sample peak');
console.log(`     M ${momentary} · I ${integrated} · ${peak}`);
const lufs = (text) => parseFloat(text.replace('−', '-'));
check(Number.isFinite(lufs(momentary)) && lufs(momentary) < 0 && lufs(momentary) > -60, 'momentary loudness reads a plausible LUFS value');
check(Number.isFinite(lufs(integrated)), 'integrated loudness accumulates while playing');
check(!/−∞/.test(peak), 'sample peaks are measured');
check((await painted()) > 2000, 'the spectrum is drawn');
await page.screenshot({ path: process.env.QA_SHOT ?? '/tmp/qa-analyzer.png' });

await panel.getByRole('tab', { name: 'Stereo' }).click();
await page.waitForTimeout(400);
check((await painted()) > 200, 'the stereo field is drawn');

await page.evaluate(() => window.openbeats.getState().stop());
await panel.getByRole('button', { name: 'Reset' }).click();
check((await stat('Integrated')).startsWith('−∞'), 'Reset clears integrated loudness');
await panel.getByRole('button', { name: 'Close' }).click();
check((await page.getByRole('dialog', { name: 'Master analyzer' }).count()) === 0, 'Close hides the panel');
check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
process.exit(failures ? 1 : 0);
