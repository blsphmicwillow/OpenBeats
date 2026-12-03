#!/usr/bin/env node
/**
 * MIDI learn in the real UI: right-click a mixer fader, choose Link to MIDI
 * controller, send a CC, and check the link sticks and moves the fader.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-midilearn.mjs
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

await page.evaluate(() => window.openbeats.getState().setUI({ tab: 'mixer' }));
await page.waitForTimeout(400);
const fader = page.locator('.strip:not(.master) .fader-wrap').first();
await fader.click({ button: 'right' });
await page.getByRole('menuitem', { name: 'Link to MIDI controller' }).or(page.getByText('Link to MIDI controller')).first().click();
check(await fader.evaluate((el) => el.classList.contains('midi-learning')), 'the fader waits for a controller');

const stripId = await page.evaluate(() => window.openbeats.getState().ui.midiLearn?.id);
await page.evaluate(() => window.openbeatsMidi({ type: 'cc', controller: 21, value: 0, channel: 0 }));
await page.waitForTimeout(100);
check(await fader.evaluate((el) => el.classList.contains('midi-linked')), 'the fader shows it is linked');
await page.evaluate(() => window.openbeatsMidi({ type: 'cc', controller: 21, value: 1, channel: 0 }));
await page.waitForTimeout(100);
const gain = await page.evaluate((id) => window.openbeats.getState().project.strips.find((s) => s.id === id).gain, stripId);
check(gain === 1.3, `CC 21 at full drives the fader to max (${gain})`);
check(Number(await fader.getAttribute('aria-valuenow')) === 1.3, 'the fader on screen follows');

await fader.click({ button: 'right' });
await page.getByText(/Remove MIDI link/).first().click();
check(await page.evaluate(() => (window.openbeats.getState().project.midiLinks ?? []).length === 0), 'Remove MIDI link unlinks it');
check(errors.length === 0, `no page errors${errors.length ? `: ${errors.join(' | ')}` : ''}`);
await browser.close();
process.exit(failures ? 1 : 0);
