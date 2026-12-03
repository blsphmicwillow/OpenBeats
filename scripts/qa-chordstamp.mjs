#!/usr/bin/env node
/**
 * Chord stamps: pick "Triad in key" in C major, click the piano roll grid
 * once, and check one click placed a diatonic triad at one start, then that
 * one Undo removes it.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-chordstamp.mjs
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

const notesOf = () =>
  page.evaluate(() => {
    const s = window.openbeats.getState();
    const pat = s.project.patterns.find((p) => p.id === s.project.currentPattern);
    return (pat.notes[s.project.selectedChannel] ?? []).map((n) => ({ pitch: n.pitch, start: n.start }));
  });

await page.evaluate(() => {
  const s = window.openbeats.getState();
  const lead = s.project.channels.find((c) => c.preset === 'chords') ?? s.project.channels[0];
  s.selectChannel(lead.id);
  s.applyNoteTool(lead.id, () => []);
  s.setUI({ tab: 'pianoroll' });
});
await page.locator('.pr-grid').waitFor();
// Key C, scale Major, stamp Triad in key.
await page.getByLabel('Chord stamp').selectOption('key3');
const keySelect = page.locator('select').filter({ has: page.locator('option', { hasText: /^C#$/ }) }).first();
await keySelect.selectOption('0');
await page.locator('select').filter({ has: page.locator('option', { hasText: /^Dorian$/ }) }).first().selectOption('Major');

const before = (await notesOf()).length;
const grid = await page.locator('.pr-grid').boundingBox();
await page.locator('.pr-grid').click({ position: { x: 45, y: grid.height / 2 } });
const notes = await notesOf();
check(notes.length - before === 3, `one click placed ${notes.length - before} notes`);
const pitches = notes.map((n) => n.pitch).sort((a, b) => a - b);
const starts = new Set(notes.map((n) => n.start));
check(starts.size === 1, 'all on the same step');
const MAJOR = [0, 2, 4, 5, 7, 9, 11];
check(pitches.every((p) => MAJOR.includes(p % 12)), `every note is in C major (${pitches.join(', ')})`);
const thirds = [pitches[1] - pitches[0], pitches[2] - pitches[1]];
check(thirds.every((g) => g === 3 || g === 4), `stacked in thirds (${thirds.join(', ')})`);
await page.evaluate(() => window.openbeats.getState().undo());
check((await notesOf()).length === before, 'one Undo removes the whole chord');
check(errors.length === 0, `no page errors${errors.length ? `: ${errors.join(' | ')}` : ''}`);
await browser.close();
process.exit(failures ? 1 : 0);
