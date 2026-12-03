#!/usr/bin/env node
/**
 * Freeze and mixer-folder smoke test against a running dev server:
 * freeze a channel-fed strip, edit a note to make the freeze stale, then put
 * another strip in a folder and collapse it.
 *
 *   npm run dev            # in one terminal (port 3000)
 *   npm run qa:freeze      # in another
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const browser = await chromium.launch(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {});
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const errors = [];
page.on('pageerror', (error) => errors.push(error.message));
let failures = 0;

function check(condition, message) {
  if (condition) {
    console.log(`ok - ${message}`);
  } else {
    failures += 1;
    console.log(`FAIL - ${message}`);
  }
}

try {
  await page.goto(URL, { waitUntil: 'networkidle' });
  await page.evaluate(async () => {
    const { useApp } = await import('/src/store.ts');
    const store = useApp.getState();
    store.newProject('demo');
    if (!useApp.getState().transport.songMode) useApp.getState().toggleSongMode();
    useApp.getState().setUI({ tab: 'mixer', tutorialStep: null });
  });
  await page.waitForSelector('.mixer .strip');
  const stripCount = await page.locator('.strip').count();
  check(stripCount > 1, 'demo project shows more than one mixer strip');

  let frozenId = null;
  for (let index = 1; index < stripCount && frozenId === null; index += 1) {
    await page.locator('.strip').nth(index).click({ button: 'right' });
    const item = page.getByRole('menuitem', { name: 'Freeze strip', exact: true });
    if (await item.isVisible().catch(() => false)) {
      if (await item.isEnabled()) {
        await item.click();
        frozenId = await page.evaluate(async () => {
          const { useApp } = await import('/src/store.ts');
          return useApp.getState().project.strips.find((strip) => strip.frozen)?.id ?? null;
        });
      } else {
        await page.keyboard.press('Escape');
      }
    }
    if (frozenId === null) await page.keyboard.press('Escape');
  }
  check(frozenId !== null, 'a channel-fed strip can be frozen');
  if (frozenId === null) throw new Error('no strip could be frozen');
  await page.waitForSelector('.strip.frozen', { timeout: 30000 });
  check(await page.locator('.strip.frozen').count() === 1, 'the frozen strip is marked in the mixer');
  check(await page.locator('.strip.frozen .insert-slot.frozen').count() > 0, 'frozen inserts are read-only');

  await page.locator('.strip.frozen').click({ button: 'right' });
  check(
    await page.getByRole('menuitem', { name: 'Convert frozen audio to a Playlist clip', exact: true }).isVisible(),
    'the frozen strip offers conversion to a Playlist clip',
  );
  await page.keyboard.press('Escape');

  await page.evaluate(async (id) => {
    const { useApp } = await import('/src/store.ts');
    const store = useApp.getState();
    const channel = store.project.channels.find((candidate) => candidate.mixer === id);
    if (channel) store.toggleStep(channel.id, 0);
  }, frozenId);
  await page.waitForSelector('.strip.stale', { timeout: 5000 });
  check(await page.locator('.strip.stale .strip-stale').isVisible(), 'editing the strip marks its freeze out of date');

  const folderStrip = page.locator('.strip:not(.master)').nth(1);
  await folderStrip.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'New folder', exact: true }).click();
  await page.waitForSelector('.mx-folder-head:not(.empty)');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.mx-folder-name');
  check(await page.locator('.mx-folder-strips .strip').count() === 1, 'the new folder holds the strip');

  const header = page.locator('.mx-folder-head:not(.empty)').last();
  await header.getByTitle('Collapse folder').click();
  await page.waitForSelector('.strip.collapsed');
  check(await header.locator('.mx-folder-name').isVisible(), 'the collapsed folder keeps its header');
  const meterHeight = await page.locator('.strip.collapsed .meter i').first().evaluate((el) => getComputedStyle(el).height);
  check(meterHeight === '0px', 'a collapsed folder stops its strip meters');
  check(await page.locator('.chan-freeze').count() > 0, 'the channel rack marks the frozen channel');
} catch (error) {
  failures += 1;
  console.log(`FAIL - ${error instanceof Error ? error.message : String(error)}`);
} finally {
  await browser.close();
}

for (const error of errors) console.log(`page error: ${error}`);
if (failures) {
  console.log(`qa:freeze found ${failures} problem${failures === 1 ? '' : 's'}.`);
  process.exit(1);
}
console.log('qa:freeze passed - freeze, stale badge, folder creation and collapse all work.');
