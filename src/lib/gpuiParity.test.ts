import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildPlaybackSnapshot } from './nativeAudio';
import { EFFECT_DEFS, PRESETS, blankProject } from '../model/defaults';
import { DICTIONARIES } from '../i18n/locales';
import { LANGUAGES } from '../i18n/languages';
import type { Project } from '../model/types';

// The GPUI app (src-tauri/crates/openbeats-app) reads data exported from the
// web app and checks its Rust ports against web output. This test keeps those
// files equal to what the web app has now, so a change here that the GPUI app
// has not picked up fails.
// Regenerate with: UPDATE_GPUI_FIXTURES=1 npx vitest run src/lib/gpuiParity.test.ts
const APP = 'src-tauri/crates/openbeats-app';
const UPDATE = Boolean(process.env.UPDATE_GPUI_FIXTURES);

function check(path: string, value: unknown) {
  const text = `${JSON.stringify(value, null, 2)}\n`;
  if (UPDATE) {
    mkdirSync(path.slice(0, path.lastIndexOf('/')), { recursive: true });
    writeFileSync(path, text);
  }
  expect(existsSync(path), `${path} is missing; regenerate it`).toBe(true);
  expect(JSON.parse(readFileSync(path, 'utf8'))).toEqual(JSON.parse(text));
}

describe('GPUI parity fixtures', () => {
  it('demo.playback.json matches buildPlaybackSnapshot', () => {
    const file = JSON.parse(readFileSync(`${APP}/tests/fixtures/demo.obeats`, 'utf8')) as {
      project: Project;
    };
    check(`${APP}/tests/fixtures/demo.playback.json`, buildPlaybackSnapshot(file.project, false, 0));
    check(`${APP}/tests/fixtures/demo.song.playback.json`, buildPlaybackSnapshot(file.project, true, 0));
  });

  it('assets/blank.obeats matches blankProject', () => {
    // Ids and the timestamp change on every call; give them stable values.
    const seen = new Map<string, string>();
    const text = JSON.stringify(blankProject()).replace(/\b([a-z]+)_[0-9a-z]+_[0-9a-z]+\b/g, (id, prefix: string) => {
      if (!seen.has(id)) seen.set(id, `${prefix}_0_${(seen.size + 1).toString(36)}`);
      return seen.get(id)!;
    });
    const project = { ...(JSON.parse(text) as Project), updatedAt: 0 };
    check(`${APP}/assets/blank.obeats`, { format: 'openbeats-project', version: 1, project });
  });

  it('assets/presets.json matches PRESETS', () => {
    check(`${APP}/assets/presets.json`, PRESETS);
  });

  it('assets/effects.json matches EFFECT_DEFS', () => {
    check(`${APP}/assets/effects.json`, Object.values(EFFECT_DEFS));
  });

  it('assets/i18n matches the locale dictionaries', () => {
    check(`${APP}/assets/i18n/languages.json`, LANGUAGES);
    for (const [code, dict] of Object.entries(DICTIONARIES)) {
      if (code === 'en') continue;
      check(`${APP}/assets/i18n/${code}.json`, dict);
    }
  });
});
