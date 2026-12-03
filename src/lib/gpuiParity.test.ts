import { readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildPlaybackSnapshot } from './nativeAudio';
import type { Project } from '../model/types';

// The GPUI app (src-tauri/crates/openbeats-app) ports buildPlaybackSnapshot to
// Rust and checks itself against demo.playback.json. This test keeps that
// file equal to what the web app produces, so a change here that the Rust
// port has not followed fails one side or the other.
// Regenerate with: UPDATE_GPUI_FIXTURES=1 npx vitest run src/lib/gpuiParity.test.ts
const DIR = 'src-tauri/crates/openbeats-app/tests/fixtures';

describe('GPUI parity fixtures', () => {
  it('demo.playback.json matches buildPlaybackSnapshot', () => {
    const file = JSON.parse(readFileSync(`${DIR}/demo.obeats`, 'utf8')) as { project: Project };
    const actual = JSON.stringify(buildPlaybackSnapshot(file.project, false, 0), null, 2);
    if (process.env.UPDATE_GPUI_FIXTURES) writeFileSync(`${DIR}/demo.playback.json`, actual);
    expect(JSON.parse(readFileSync(`${DIR}/demo.playback.json`, 'utf8'))).toEqual(JSON.parse(actual));
  });
});
