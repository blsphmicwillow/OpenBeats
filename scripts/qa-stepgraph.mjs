#!/usr/bin/env node
/**
 * Step graph in the real UI: turn on Graph, put four steps on the selected
 * channel, drag a falling line across the bars, and check the velocities
 * follow and the bars line up with their steps.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-stepgraph.mjs [screenshot.png]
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

const channelId = await page.evaluate(() => {
  const s = window.openbeats.getState();
  const id = s.project.channels[0].id;
  s.selectChannel(id);
  s.clearChannelSteps(id);
  for (const step of [0, 4, 8, 12]) s.toggleStep(id, step);
  return id;
});
await page.getByRole('button', { name: 'Graph' }).click();
const graph = page.locator('.step-graph-cells');
await graph.waitFor();
check((await page.locator('.graph-cell .graph-bar').count()) === 4, 'four bars for four steps');

// Bars line up with their step buttons.
const stepBox = await page.locator('.chan-row.selected .step').nth(8).boundingBox();
const cellBox = await page.locator('.graph-cell').nth(8).boundingBox();
check(Math.abs(stepBox.x - cellBox.x) < 1.5, `bar 9 sits under step 9 (${stepBox.x.toFixed(1)} vs ${cellBox.x.toFixed(1)})`);

// Drag from the top of step 1 to near the bottom of step 13.
const first = await page.locator('.graph-cell').nth(0).boundingBox();
const last = await page.locator('.graph-cell').nth(12).boundingBox();
await page.mouse.move(first.x + 8, first.y + 1);
await page.mouse.down();
await page.mouse.move(last.x + 8, last.y + last.height * 0.8, { steps: 3 });
await page.mouse.up();
const vels = await page.evaluate((id) => {
  const s = window.openbeats.getState();
  const pat = s.project.patterns.find((p) => p.id === s.project.currentPattern);
  return pat.notes[id].slice().sort((a, b) => a.start - b.start).map((n) => n.vel);
}, channelId);
console.log('velocities', vels.join(', '));
check(vels[0] > 0.9 && vels[3] < 0.35, 'the line runs from loud to quiet');
check(vels[0] > vels[1] && vels[1] > vels[2] && vels[2] > vels[3], 'each step is quieter than the last');
const past = await page.evaluate(() => window.openbeats.getState().history.past.length);
await page.evaluate(() => window.openbeats.getState().undo());
const after = await page.evaluate((id) => {
  const s = window.openbeats.getState();
  return s.project.patterns.find((p) => p.id === s.project.currentPattern).notes[id].map((n) => n.vel);
}, channelId);
check(after.every((v) => v === 0.85), `one undo restores the drag (${past} history entries)`);

if (process.argv[2]) await page.locator('.rack').screenshot({ path: process.argv[2] });
check(errors.length === 0, `no page errors${errors.length ? `: ${errors.join(' | ')}` : ''}`);
await browser.close();
process.exit(failures ? 1 : 0);
