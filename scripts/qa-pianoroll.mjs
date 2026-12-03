#!/usr/bin/env node
/**
 * Piano roll tools in the real UI: Shift+drag box selection, Ctrl+D duplicate,
 * arrow-key transpose, the Tools menu (Legato) and ghost notes.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-pianoroll.mjs
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const browser = await chromium.launch(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {});
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
await page.goto(URL, { waitUntil: 'networkidle' });

const notes = () =>
  page.evaluate(async () => {
    const { useApp, channelNotes } = await import('/src/store.ts');
    const s = useApp.getState();
    return channelNotes(s.project, s.project.selectedChannel).map(({ pitch, start, len }) => ({ pitch, start, len }));
  });

await page.evaluate(async () => {
  const { useApp, currentPattern } = await import('/src/store.ts');
  const { blankProject } = await import('/src/model/defaults.ts');
  const project = blankProject();
  const bass = project.channels[3];
  project.selectedChannel = bass.id;
  const pattern = currentPattern(project);
  pattern.notes[bass.id] = [
    { id: 'a', pitch: 60, start: 0, len: 1, vel: 0.8 },
    { id: 'b', pitch: 64, start: 0, len: 1, vel: 0.8 },
    { id: 'c', pitch: 67, start: 4, len: 1, vel: 0.8 },
  ];
  pattern.notes[project.channels[0].id] = [{ id: 'k', pitch: 36, start: 0, len: 1, vel: 0.8 }];
  useApp.setState({ project });
  useApp.getState().setUI({ tab: 'pianoroll', tutorialStep: null });
});
await page.waitForTimeout(300);

let failures = 0;
const check = (ok, what) => {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
};

// Box-select the first two notes (start 0, pitches 60/64).
const a = await page.locator('.pr-note').nth(0).boundingBox();
const b = await page.locator('.pr-note').nth(1).boundingBox();
const grid = await page.locator('.pr-grid').boundingBox();
// From empty grid below-right of the chord to above-left of it.
await page.keyboard.down('Shift');
await page.mouse.move(grid.x + a.width * 1.5, a.y + 30);
await page.mouse.down();
await page.mouse.move(grid.x + 2, b.y + 4, { steps: 6 });
await page.mouse.up();
await page.keyboard.up('Shift');
check((await page.locator('.pr-note.selected').count()) === 2, 'Shift+drag selects the two-note chord');

await page.keyboard.press('Control+d');
let now = await notes();
check(now.length === 5 && now.filter((n) => n.start === 1).length === 2, 'Ctrl+D duplicates the selection after itself');

await page.keyboard.press('ArrowUp');
now = await notes();
check(now.filter((n) => n.start === 1).map((n) => n.pitch).sort().join() === '61,65', 'ArrowUp transposes only the selection');

await page.keyboard.press('Escape');
await page.getByRole('button', { name: /^Tools/ }).click();
await page.getByText('Legato', { exact: true }).click();
now = await notes();
check(now.find((n) => n.start === 0 && n.pitch === 60)?.len === 1 && now.find((n) => n.start === 1)?.len === 3, 'Tools → Legato on every note');

await page.getByRole('button', { name: 'Ghosts' }).click();
check((await page.locator('.pr-note.ghost').count()) === 1, 'Ghosts shows the kick note');

check(errors.length === 0, `no page errors ${errors.join('; ')}`);
await browser.close();
process.exit(failures ? 1 : 0);
