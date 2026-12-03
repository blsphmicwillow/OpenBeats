#!/usr/bin/env node
/**
 * Sidechain ducking: set Chords' strip to duck from the Kick strip in the
 * mixer UI, then render offline with the kick at zero gain (so only the pad is
 * heard) and check the pad dips right after each kick and recovers between
 * kicks, and does not dip with the sidechain off.
 *
 *   npm run dev                   # port 3000
 *   node scripts/qa-sidechain.mjs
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

// A one-bar pattern: kick on every beat, one long pad chord, nothing else.
const ids = await page.evaluate(() => {
  const useApp = window.openbeats;
  const project = structuredClone(useApp.getState().project);
  const kick = project.channels.find((c) => c.preset === 'kick');
  const pad = project.channels.find((c) => c.preset === 'chords');
  const pattern = project.patterns.find((p) => p.id === project.currentPattern);
  pattern.bars = 1;
  for (const id of Object.keys(pattern.notes)) pattern.notes[id] = [];
  pattern.notes[kick.id] = [0, 4, 8, 12].map((start, i) => ({ id: `k${i}`, pitch: 36, start, len: 1, vel: 1 }));
  pattern.notes[pad.id] = [60, 64, 67].map((pitch, i) => ({ id: `p${i}`, pitch, start: 0, len: 16, vel: 0.9 }));
  project.clips = [{ id: 'qa-clip', pattern: pattern.id, track: 0, start: 0, len: 16 }];
  project.audioClips = [];
  project.bpm = 120;
  project.swing = 0;
  project.strips = project.strips.map((s) => ({ ...s, effects: [], sidechain: null }));
  useApp.setState((s) => ({ project, transport: { ...s.transport, songMode: false } }));
  useApp.getState().setUI({ tab: 'mixer' });
  useApp.setState((s) => ({ project: { ...s.project, selectedStrip: pad.mixer } }));
  return { kickStrip: kick.mixer, padStrip: pad.mixer };
});
await page.waitForTimeout(300);
await page.getByLabel('Sidechain key strip').selectOption(String(ids.kickStrip));
const setting = await page.evaluate((id) => window.openbeats.getState().project.strips.find((s) => s.id === id).sidechain, ids.padStrip);
check(setting?.from === ids.kickStrip && setting.amount === 0.6, `the UI keys the pad from the kick (${JSON.stringify(setting)})`);
await page.locator('.strip-duck').first().waitFor();

const measure = (amount) =>
  page.evaluate(
    async ({ ids, amount }) => {
      const { renderSongToBuffer } = await import('/src/audio/export.ts');
      const project = structuredClone(window.openbeats.getState().project);
      // Silence the kick itself (its notes still key the ducker) so only the pad is measured.
      project.channels = project.channels.map((c) => (c.mixer === ids.kickStrip ? { ...c, gain: 0 } : c));
      project.strips = project.strips.map((s) =>
        s.id === ids.padStrip ? { ...s, sidechain: amount === null ? null : { from: ids.kickStrip, amount } } : s,
      );
      // Pattern mode renders the current pattern once.
      const buffer = await renderSongToBuffer(project, { sampleRate: 44100, tailSeconds: 0 });
      const data = buffer.getChannelData(0);
      const rms = (from, to) => {
        let sum = 0;
        const a = Math.round(from * 44100);
        const b = Math.round(to * 44100);
        for (let i = a; i < b; i++) sum += data[i] * data[i];
        return Math.sqrt(sum / Math.max(1, b - a));
      };
      // Beats every 0.5 s; skip the first beat (pad attack). After the hit vs before the next.
      const after = [0.5, 1.0, 1.5].map((t) => rms(t + 0.01, t + 0.05));
      const before = [0.5, 1.0, 1.5].map((t) => rms(t + 0.35, t + 0.45));
      const mean = (xs) => xs.reduce((x, y) => x + y, 0) / xs.length;
      return { after: mean(after), before: mean(before) };
    },
    { ids, amount },
  );

const ducked = await measure(1);
const dry = await measure(null);
const ratio = (m) => 20 * Math.log10(m.after / m.before);
console.log(`ducked: after ${ducked.after.toFixed(4)} before ${ducked.before.toFixed(4)} (${ratio(ducked).toFixed(1)} dB)`);
console.log(`dry:    after ${dry.after.toFixed(4)} before ${dry.before.toFixed(4)} (${ratio(dry).toFixed(1)} dB)`);
check(dry.before > 0.005, 'the pad is audible');
check(ratio(ducked) < -10, 'with the sidechain the pad dips more than 10 dB on each kick');
check(Math.abs(ratio(dry)) < 3, 'without it the pad holds steady');
check(errors.length === 0, `no page errors${errors.length ? `: ${errors.join(' | ')}` : ''}`);
await browser.close();
process.exit(failures ? 1 : 0);
