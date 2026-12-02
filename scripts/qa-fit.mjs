#!/usr/bin/env node
/**
 * Layout contract: at every window size from the app minimum (1024 x 640,
 * see src-tauri/tauri.conf.json) upwards, the studio fits. Nothing spills
 * past the window, all workspace tabs are visible, the workspace keeps
 * >= 420 px, toolbar labels stay beside their controls, the playlist help
 * line stays on one row, and the mixer strips keep usable height.
 *
 *   npm run dev            # in one terminal (port 3000)
 *   npm run qa:fit         # in another
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const SIZES = [[1024, 640], [1100, 700], [1280, 720], [1366, 768], [1440, 900], [1920, 1080], [2560, 1440]];
const TABS = ['playlist', 'pianoroll', 'mixer', 'history', 'changelog'];

function measure() {
  const problems = [];
  const doc = document.documentElement;
  if (doc.scrollWidth > innerWidth + 1) problems.push(`page wider than window (${doc.scrollWidth})`);
  if (doc.scrollHeight > innerHeight + 1) problems.push(`page taller than window (${doc.scrollHeight})`);
  const tabs = document.querySelector('.tabs').getBoundingClientRect();
  for (const tab of document.querySelectorAll('.tabs .tab')) {
    const r = tab.getBoundingClientRect();
    if (r.right > tabs.right + 1 || r.left < tabs.left - 1) problems.push(`tab "${tab.textContent.trim()}" not fully visible`);
  }
  const main = document.querySelector('.main').getBoundingClientRect();
  if (main.width < 420) problems.push(`workspace only ${Math.round(main.width)}px wide`);
  const foot = document.querySelector('.playlist-foot');
  if (foot && foot.getBoundingClientRect().height > 24) problems.push('playlist help wraps');
  for (const label of document.querySelectorAll('.toolbar .lbl')) {
    const next = label.nextElementSibling;
    if (next && Math.abs(next.getBoundingClientRect().top - label.getBoundingClientRect().top) > 12) {
      problems.push(`toolbar label "${label.textContent.trim()}" separated from its control`);
    }
  }
  const strips = document.querySelector('.mx-scroll');
  if (strips && strips.getBoundingClientRect().height < 170) problems.push(`mixer strips only ${Math.round(strips.getBoundingClientRect().height)}px tall`);
  return problems;
}

// QA_CHROMIUM points at a specific Chromium when Playwright's own download is absent.
const browser = await chromium.launch(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {});
let failures = 0;
for (const [width, height] of SIZES) {
  for (const tab of TABS) {
    const page = await browser.newPage({ viewport: { width, height } });
    await page.goto(URL, { waitUntil: 'networkidle' });
    await page.evaluate(async (id) => {
      const { useApp } = await import('/src/store.ts');
      useApp.getState().setUI({ tab: id, tutorialStep: null });
    }, tab);
    await page.waitForTimeout(250);
    const problems = await page.evaluate(measure);
    if (problems.length) {
      failures += problems.length;
      console.log(`FAIL ${width}x${height} ${tab}: ${problems.join('; ')}`);
    }
    await page.close();
  }
  console.log(`${width}x${height} checked`);
}
await browser.close();
if (failures) process.exit(1);
console.log('qa:fit passed — the layout fits at every size from 1024 x 640 up.');
