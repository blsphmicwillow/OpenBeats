#!/usr/bin/env node
/**
 * Tutorial: walk every step with → and check each one that names a target
 * spotlights a visible element, the tab it needs is open, and Escape ends the
 * tour. Runs in English and German (translated steps).
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-tutorial.mjs [screenshot-dir]
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const shots = process.argv[2];
const browser = await chromium.launch({
  ...(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {}),
});
let failures = 0;
const check = (ok, what) => {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
};

for (const language of ['en', 'de']) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  await context.addInitScript((lang) => localStorage.setItem('openbeats.settings.v1', JSON.stringify({ tutorialDone: true, language: lang })), language);
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(URL, { waitUntil: 'networkidle' });
  await page.waitForTimeout(2000);
  await page.evaluate(() => window.openbeats.getState().setUI({ tutorialStep: 0 }));
  await page.locator('.tour-tip').waitFor();
  const total = Number((await page.locator('.tour-tip .step-count').textContent()).split('/')[1]);
  const titles = [];
  let missing = [];
  for (let i = 0; i < total; i += 1) {
    await page.waitForTimeout(250);
    const title = (await page.locator('.tour-tip h3').textContent()).replace(/\d+\/\d+$/, '').trim();
    titles.push(title);
    const spot = await page.locator('.tour-spot').count();
    const tip = await page.locator('.tour-tip').boundingBox();
    const onScreen = tip && tip.y >= 0 && tip.y + Math.min(tip.height, 200) <= 900 && tip.x >= 0 && tip.x + tip.width <= 1440;
    if (!onScreen) missing.push(`${title} (tip off-screen)`);
    // Steps 0 and the last one are centred and have no target.
    if (i > 0 && i < total - 1 && spot === 0) missing.push(title);
    if (shots && language === 'en') await page.screenshot({ path: `${shots}/tour-${String(i + 1).padStart(2, '0')}.png` });
    if (/Session/.test(title)) check((await page.evaluate(() => window.openbeats.getState().ui.tab)) === 'session', `${language}: Session step opens the Session tab`);
    await page.keyboard.press('ArrowRight');
  }
  check(total >= 15, `${language}: ${total} steps`);
  check(missing.length === 0, `${language}: every targeted step spotlights its element${missing.length ? ' — missing: ' + missing.join(', ') : ''}`);
  check((await page.locator('.tour-tip').count()) === 0, `${language}: → past the last step ends the tour`);
  if (language === 'de') check(titles.includes('Die Piano Roll') && titles.includes('Session-Ansicht'), 'de: step titles are translated');
  // Rich marks render: a keycap and bold text.
  await page.evaluate(() => window.openbeats.getState().setUI({ tutorialStep: 0 }));
  await page.locator('.tour-tip').waitFor();
  check((await page.locator('.tour-tip .kbd').count()) >= 1, `${language}: [[Key]] renders as a keycap`);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  check((await page.locator('.tour-tip').count()) === 0, `${language}: Escape ends the tour`);
  check(errors.length === 0, `${language}: no page errors${errors.length ? ': ' + errors.join(' | ') : ''}`);
  await context.close();
}
await browser.close();
process.exit(failures ? 1 : 0);
