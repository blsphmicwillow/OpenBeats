#!/usr/bin/env node
/**
 * Step chance, ratchets and conditions: right-click a lit kick step, set
 * 50% chance, ×3 ratchet and "Loop 2 of 4" from the flyouts, and check the
 * project, the step badge and that a Web Audio loop schedules the ratchet
 * retriggers between steps.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-stepchance.mjs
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

const kick = await page.evaluate(() => {
  const s = window.openbeats.getState();
  const ch = s.project.channels[0];
  const pat = s.project.patterns.find((p) => p.id === s.project.currentPattern);
  const lit = (pat.notes[ch.id] ?? []).map((n) => n.start).sort((a, b) => a - b);
  return { id: ch.id, name: ch.name, step: lit[0] };
});
const cell = page.getByRole('button', { name: new RegExp(`^${kick.name} step ${kick.step + 1}, active`) });

const pick = async (row, item) => {
  await cell.click({ button: 'right' });
  await page.getByRole('menuitem', { name: new RegExp(`^${row}`) }).hover();
  await page.getByRole('menuitem', { name: item, exact: true }).click();
};
await pick('Chance', '50%');
await pick('Ratchet', '×3');
await pick('Condition', 'Loop 2 of 4');

const note = await page.evaluate(({ id, step }) => {
  const s = window.openbeats.getState();
  const pat = s.project.patterns.find((p) => p.id === s.project.currentPattern);
  return pat.notes[id].find((n) => Math.abs(n.start - step) < 0.01);
}, kick);
check(note.chance === 0.5 && note.ratchet === 3 && note.cond?.n === 2 && note.cond?.of === 4, `step saved ${JSON.stringify({ chance: note.chance, ratchet: note.ratchet, cond: note.cond })}`);
const badge = await cell.evaluate((el) => ({ logic: el.dataset.logic, cls: el.className, title: el.title }));
check(badge.cls.includes('has-logic') && badge.logic === '×3', `badge ${badge.logic}`);
check(/50% ×3 2:4/.test(badge.title), `tooltip: ${badge.title}`);

// The condition alone: loop 2 of 4 plays, loop 1 does not (chance off for this check).
const events = await page.evaluate(async ({ id, step }) => {
  const s = window.openbeats.getState();
  s.setStepLogic(id, step, { chance: 1 });
  const seq = await import('/src/audio/sequencer.ts');
  const p = window.openbeats.getState().project;
  const pick = (it) => seq.eventsAtPatternStep(p, p.currentPattern, step, it).filter((e) => e.channelId === id).map((e) => e.offset ?? 0);
  return { loop1: pick(0), loop2: pick(1) };
}, kick);
check(events.loop1.length === 0, 'loop 1 is silent (2:4)');
check(events.loop2.length === 3 && Math.abs(events.loop2[1] - events.loop2[0] - (note.len / 3)) < 0.01, `loop 2 ratchets ×3 at offsets ${events.loop2.map((x) => x.toFixed(2)).join(', ')}`);

// Re-roll from the menu.
const seedBefore = await page.evaluate(() => window.openbeats.getState().project.seed ?? 0);
await cell.click({ button: 'right' });
await page.getByRole('menuitem', { name: 'Re-roll chance steps' }).click();
check((await page.evaluate(() => window.openbeats.getState().project.seed)) !== seedBefore, 're-roll changes the seed');

await page.evaluate(() => window.openbeats.getState().setStepLogic(window.openbeats.getState().project.channels[0].id, 0, { chance: 0.25 }));
await page.locator('.chan-steps').first().screenshot({ path: process.env.QA_SHOT ?? '/tmp/qa-stepchance.png' });
check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
console.log(failures ? `${failures} failure(s)` : 'all ok');
process.exit(failures ? 1 : 0);
