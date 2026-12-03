#!/usr/bin/env node
/**
 * Context-menu submenus: the Piano roll "Tools" menu's Quantize flyout opens
 * on hover and its items run; keyboard → opens, ← returns, Escape closes.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-submenu.mjs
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
const menus = () => page.locator('.ctxmenu').count();

await page.evaluate(() => {
  const s = window.openbeats.getState();
  s.openMenu(200, 200, [
    { label: 'Plain', onClick: () => (window.__picked = 'plain') },
    { label: 'More', submenu: [{ label: 'Inner A', onClick: () => (window.__picked = 'a') }, { label: 'Inner B', onClick: () => (window.__picked = 'b') }] },
  ]);
});
await page.getByRole('menuitem', { name: /More/ }).hover();
check((await menus()) === 2, 'hover opens the flyout');
await page.screenshot({ path: process.env.QA_SHOT ?? '/tmp/qa-submenu.png', clip: { x: 150, y: 150, width: 500, height: 200 } });
await page.getByRole('menuitem', { name: 'Inner B' }).click();
check((await page.evaluate(() => window.__picked)) === 'b', 'flyout item runs');
check((await menus()) === 0, 'menu closes after a pick');

// Keyboard: focus More, → opens and focuses Inner A, ← returns, Escape closes.
await page.evaluate(() =>
  window.openbeats.getState().openMenu(200, 200, [
    { label: 'Plain', onClick: () => {} },
    { label: 'More', submenu: [{ label: 'Inner A', onClick: () => (window.__picked = 'a') }] },
  ]),
);
await page.getByRole('menuitem', { name: /More/ }).focus();
await page.keyboard.press('ArrowRight');
check(await page.evaluate(() => document.activeElement?.textContent?.includes('Inner A')), '→ focuses the first flyout item');
await page.keyboard.press('ArrowLeft');
check((await menus()) === 1 && (await page.evaluate(() => document.activeElement?.textContent?.includes('More'))), '← returns to the parent row');
await page.keyboard.press('Escape');
check((await menus()) === 0, 'Escape closes the menu');

check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
console.log(failures ? `${failures} failure(s)` : 'all ok');
process.exit(failures ? 1 : 0);
