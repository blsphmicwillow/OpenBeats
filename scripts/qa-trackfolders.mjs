#!/usr/bin/env node
/**
 * Playlist track folders: make a folder from track 3's menu, add track 1 to
 * it, check members move together with their clips, collapse it (members
 * hide, the header shows their clips), mute the folder, and ungroup.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-trackfolders.mjs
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
const state = () =>
  page.evaluate(() => {
    const p = window.openbeats.getState().project;
    return {
      names: p.tracks.map((t) => t.name),
      folders: (p.trackFolders ?? []).map((f) => ({ ...f, members: p.tracks.flatMap((t, i) => (t.folder === f.id ? [i] : [])) })),
      clipTracks: Object.fromEntries(p.clips.map((c) => [c.id, c.track])),
      mutes: p.tracks.map((t) => t.mute),
    };
  });

await page.evaluate(() => window.openbeats.getState().setUI({ tab: 'playlist' }));
await page.waitForTimeout(300);
const before = await state();
const third = before.names[2];
const first = before.names[0];
const clipOnThird = Object.entries(before.clipTracks).find(([, t]) => t === 2)?.[0];

const head = (name) => page.locator('.track-row:not(.folder-row) .track-head').filter({ has: page.locator('.tname', { hasText: new RegExp(`^${name}$`) }) });
await head(third).click({ button: 'right' });
await page.getByRole('menuitem', { name: /^Folder/ }).hover();
await page.getByRole('menuitem', { name: 'New folder with this track' }).click();
let s = await state();
check(s.folders.length === 1 && s.folders[0].members.join() === '2', `folder created with track 3 (${JSON.stringify(s.folders.map((f) => f.members))})`);
check((await page.locator('.folder-row').count()) === 1, 'folder header row drawn');

await head(first).click({ button: 'right' });
await page.getByRole('menuitem', { name: /^Folder/ }).hover();
await page.getByRole('menuitem', { name: s.folders[0].name, exact: true }).click();
s = await state();
check(s.folders[0].members.join() === '0,1', `track 1 joined; members now ${s.folders[0].members.join(',')}`);
check(s.names[0] === first && s.names[1] === third, `members sit together: ${s.names.slice(0, 3).join(', ')}`);
if (clipOnThird) check(s.clipTracks[clipOnThird] === 1, 'track 3 clips moved with it');
await page.screenshot({ path: process.env.QA_SHOT ?? '/tmp/qa-trackfolders.png', clip: { x: 700, y: 50, width: 740, height: 330 } });

await page.locator('.folder-toggle').click();
s = await state();
check(s.folders[0].collapsed, 'folder collapsed');
check((await head(first).count()) === 0 && (await head(third).count()) === 0, 'members hidden');
check((await page.locator('.folder-clip').count()) > 0, 'header shows member clips');
if (process.env.QA_SHOT) await page.screenshot({ path: process.env.QA_SHOT.replace('.png', '-collapsed.png'), clip: { x: 700, y: 50, width: 740, height: 330 } });

await page.locator('.folder-head .led', { hasText: 'M' }).click();
s = await state();
check(s.mutes[0] && s.mutes[1] && !s.mutes[2], 'folder mute mutes members only');

await page.locator('.folder-head').click({ button: 'right' });
await page.getByRole('menuitem', { name: 'Ungroup' }).click();
s = await state();
check(s.folders.length === 0 && (await page.locator('.folder-row').count()) === 0, 'ungrouped');
await page.evaluate(() => window.openbeats.getState().undo());
check((await state()).folders.length === 1, 'undo brings the folder back');

check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
console.log(failures ? `${failures} failure(s)` : 'all ok');
process.exit(failures ? 1 : 0);
