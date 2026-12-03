#!/usr/bin/env node
/**
 * Top bar fit: at common window widths the bar must not scroll sideways and
 * the right-most button (Help) must sit inside the window.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-topbar.mjs
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const browser = await chromium.launch({
  ...(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {}),
});
let failures = 0;
for (const width of [1024, 1100, 1181, 1280, 1366, 1440, 1536, 1600, 1680, 1760, 1920, 2560]) {
  const context = await browser.newContext({ viewport: { width, height: 900 } });
  await context.addInitScript(() => localStorage.setItem('openbeats.settings.v1', JSON.stringify({ tutorialDone: true })));
  const page = await context.newPage();
  await page.goto(URL, { waitUntil: 'networkidle' });
  await page.waitForTimeout(800);
  const r = await page.evaluate(() => {
    const bar = document.querySelector('.topbar');
    const help = document.querySelector('[data-tour="help"]').getBoundingClientRect();
    return { overflow: bar.scrollWidth - bar.clientWidth, helpRight: help.right };
  });
  const ok = r.overflow <= 0 && r.helpRight <= width;
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${width}px: overflow ${r.overflow}px, Help ends at ${Math.round(r.helpRight)}px`);
  await context.close();
}
await browser.close();
process.exit(failures ? 1 : 0);
