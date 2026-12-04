#!/usr/bin/env node
/**
 * Session follow actions and capture: put two patterns in a Session column,
 * give the first a "Next after 1 bar" follow action from the right-click
 * menu, arm "Capture to Playlist", launch, and check the track moves on by
 * itself. Stop, and check the take lands in the Playlist as clips.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-followactions.mjs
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

// Two patterns in track 1, scenes 1 and 2; fast tempo so a bar is short.
const ids = await page.evaluate(() => {
  const s = window.openbeats.getState();
  s.setBpm(240);
  const [a, b] = s.project.patterns;
  s.assignSessionSlot(0, 0, a.id);
  s.assignSessionSlot(0, 1, b.id);
  s.setUI({ tab: 'session' });
  return { a: a.id, b: b.id, a_name: a.name, clips: s.project.clips.length };
});
await page.waitForTimeout(300);

// Right-click the first slot → Follow action → Next, then After 1 bars.
const slot = page.getByRole('gridcell', { name: `Launch ${ids.a_name}` }).first();
await slot.click({ button: 'right' });
await page.getByText('Follow action', { exact: true }).hover();
await page.getByText(/↓\s+Next/).click();
await slot.click({ button: 'right' });
await page.getByText('Follow action', { exact: true }).hover();
await page.getByText('After 1 bars').click();
const follow = await page.evaluate(() => window.openbeats.getState().project.session.follow[0][0]);
check(follow?.action === 'next' && follow?.bars === 1, `follow action saved (${JSON.stringify(follow)})`);
check(await page.locator('.session-follow').first().isVisible(), 'slot shows the follow badge');

// Arm capture and launch.
await page.getByRole('button', { name: /Capture to Playlist/ }).click();
check(await page.evaluate(() => window.openbeats.getState().sessionCapture.armed), 'capture armed');
await slot.click();
await page.waitForFunction(() => window.openbeats.getState().session.active[0] !== null, null, { timeout: 5000 }).catch(() => {});
const first = await page.evaluate(() => window.openbeats.getState().session.active[0]);
check(first?.scene === 0, `slot 1 plays (${JSON.stringify(first)})`);
// One bar at 240 BPM is one second.
await page.waitForFunction((b) => window.openbeats.getState().session.active[0]?.pattern === b, ids.b, { timeout: 6000 }).catch(() => {});
const moved = await page.evaluate(() => window.openbeats.getState().session.active[0]);
check(moved?.pattern === ids.b && moved?.scene === 1, `follow action moved to slot 2 (${JSON.stringify(moved)})`);
await page.waitForTimeout(600);

await page.evaluate(() => window.openbeats.getState().stop());
await page.waitForTimeout(300);
const after = await page.evaluate(() => {
  const s = window.openbeats.getState();
  return { clips: s.project.clips.slice(), toast: s.ui.toast };
});
const added = after.clips.slice(ids.clips);
check(added.length === 2, `two clips captured (${added.length})`);
check(added[0]?.pattern === ids.a && added[1]?.pattern === ids.b, 'clips keep the played order');
check(added[0] && added[1] && added[1].start === added[0].start + added[0].len && added[0].len === 16, 'second clip starts where the first ended, one bar each');
check(/Captured 2 clips/.test(after.toast ?? ''), `toast: ${after.toast}`);
await page.screenshot({ path: process.env.QA_SHOT ?? '/tmp/qa-followactions.png' });

check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
console.log(failures ? `${failures} failure(s)` : 'all ok');
process.exit(failures ? 1 : 0);
