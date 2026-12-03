#!/usr/bin/env node
/**
 * Audio takes in the real UI: arm Record and the 🎙 audio arm, roll in Song
 * mode with Chromium's fake microphone, stop, and expect a Playlist audio clip
 * at the start position.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-audiotake.mjs
 */
import { chromium } from 'playwright';

const URL = process.env.QA_URL ?? 'http://localhost:3000/';
const browser = await chromium.launch({
  ...(process.env.QA_CHROMIUM ? { executablePath: process.env.QA_CHROMIUM } : {}),
  args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--autoplay-policy=no-user-gesture-required'],
});
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, permissions: ['microphone'] });
await context.addInitScript(() => localStorage.setItem('openbeats.settings.v1', JSON.stringify({ tutorialDone: true })));
const page = await context.newPage();
// The app's own store (exposed in dev builds); a fresh import can be a second module instance.
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
await page.goto(URL, { waitUntil: 'networkidle' });

let failures = 0;
const check = (ok, what) => {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
};

await page.evaluate(async () => {
  const useApp = window.openbeats;
  const project = structuredClone(useApp.getState().project);
  project.clips = [];
  project.audioClips = [];
  useApp.setState((s) => ({ project, transport: { ...s.transport, songMode: true, step: 8, anchorStep: 8 } }));
  useApp.getState().setUI({ tab: 'playlist', tutorialStep: null });
});
// Let the splash finish, then dismiss the first-run tour.
await page.waitForTimeout(2500);
await page.evaluate(async () => {
  const useApp = window.openbeats;
  useApp.getState().setUI({ tutorialStep: null });
});
await page.waitForTimeout(200);

await page.getByRole('button', { name: 'Record arm' }).click();
await page.getByRole('button', { name: 'Record audio input', exact: true }).click();
check(
  (await page.getByRole('button', { name: 'Record audio input', exact: true }).getAttribute('aria-pressed')) === 'true',
  'the audio arm toggles on',
);
await page.evaluate(async () => {
  const useApp = window.openbeats;
  useApp.getState().play(8);
});
await page.waitForTimeout(2200);
await page.evaluate(async () => {
  const useApp = window.openbeats;
  useApp.getState().stop();
});

let clips = [];
for (let i = 0; i < 40 && !clips.length; i++) {
  await page.waitForTimeout(250);
  clips = await page.evaluate(async () => {
    const useApp = window.openbeats;
    return useApp.getState().project.audioClips.map((c) => ({ name: c.name, start: c.start_tick, len: c.length_ticks, track: c.track }));
  });
}
check(clips.length === 1, `stopping places one take on the Playlist (${JSON.stringify(clips)})`);
if (clips[0]) {
  const TICKS_PER_STEP = 480 / 4; // TICKS_PER_BEAT / 4 in src/model/audioClip.ts
  check(Math.abs(clips[0].start - 8 * TICKS_PER_STEP) <= TICKS_PER_STEP, 'the take starts where recording began (step 8)');
  check(clips[0].len > 0 && /^Take \d+\./.test(clips[0].name), 'the take has audio and a Take name');
  check(clips[0].track === 0, 'the take lands on the first free track');
}
await page.screenshot({ path: process.env.QA_SHOT ?? '/tmp/qa-audiotake.png' });
check(errors.length === 0, `no page errors ${errors.join(' | ')}`);
await browser.close();
process.exit(failures ? 1 : 0);
