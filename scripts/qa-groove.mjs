#!/usr/bin/env node
/**
 * Groove extraction: take the feel of a loosely played line from the Piano
 * roll's Tools → Groove menu, straighten the notes, apply the groove back,
 * then apply a preset swing to the whole pattern.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-groove.mjs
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

// Write a loose hand-played line into the selected channel, open the Piano roll.
const ch = await page.evaluate(() => {
  const s = window.openbeats.getState();
  const id = s.project.selectedChannel;
  const played = [0, 1.18, 2.02, 3.22, 4, 5.2, 6.04, 7.21];
  s.applyNoteTool(id, () => played.map((start, i) => ({ id: `q${i}`, pitch: 60, start, len: 0.5, vel: i % 2 ? 0.5 : 0.95 })));
  s.setUI({ tab: 'pianoroll' });
  return id;
});
await page.waitForTimeout(300);
const tools = page.locator('button[aria-haspopup="menu"]', { hasText: /Tools/ }).first();
await page.keyboard.press('Control+a');
await tools.click();
await page.getByRole('menuitem', { name: /^Groove/ }).hover();
await page.getByRole('menuitem', { name: 'Extract groove from selected notes' }).click();
const grooves = await page.evaluate(() => window.openbeats.getState().project.grooves ?? []);
check(grooves.length === 1, `groove extracted (${grooves.map((g) => g.name).join(', ')})`);
check(Math.abs(grooves[0]?.slots[1].offset - 0.19) < 0.02, `off-beats lean late (${grooves[0]?.slots[1].offset})`);

// Straighten the notes, then put the extracted feel back on them.
await page.evaluate((id) => {
  const s = window.openbeats.getState();
  s.applyNoteTool(id, (l) => l.map((n) => ({ ...n, start: Math.round(n.start), vel: 0.8 })));
}, ch);
await tools.click();
await page.getByRole('menuitem', { name: /^Groove/ }).hover();
await page.getByRole('menuitem', { name: new RegExp(grooves[0].name) }).hover();
if (process.env.QA_SHOT) await page.screenshot({ path: process.env.QA_SHOT });
await page.getByRole('menuitem', { name: 'Apply (100%)' }).click();
const starts = await page.evaluate((id) => {
  const p = window.openbeats.getState().project;
  return p.patterns.find((x) => x.id === p.currentPattern).notes[id].map((n) => n.start);
}, ch);
check(Math.abs(starts[1] - 1.19) < 0.02 && starts[0] === 0, `groove applied to straight notes (${starts.slice(0, 4).join(', ')})`);

// A preset applies to the whole pattern in one undo.
await tools.click();
await page.getByRole('menuitem', { name: /^Groove/ }).hover();
await page.getByRole('menuitem', { name: /Swing 16 \(heavy\)/ }).hover();
await page.getByRole('menuitem', { name: 'Apply to the whole pattern' }).click();
check(/applied/.test(await page.evaluate(() => window.openbeats.getState().ui.toast ?? '')), 'preset applied to the pattern');

check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
console.log(failures ? `${failures} failure(s)` : 'all ok');
process.exit(failures ? 1 : 0);
