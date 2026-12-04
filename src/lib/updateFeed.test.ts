import { describe, expect, it } from 'vitest';
// The feed builder is a CI script; its pure part is tested here with the app's tests.
import { GPUI_TARGETS, REQUIRED_TARGETS, buildFeed, feedAssetName } from '../../scripts/updateFeed.mjs';

const BASE = 'https://github.com/blsphmicwillow/OpenBeats/releases/download/updates';

const FILES: Record<string, string> = {
  'windows-x86_64-nsis': 'OpenBeats_1.1.1_x64-setup.exe',
  'windows-x86_64-msi': 'OpenBeats_1.1.1_x64_en-US.msi',
  'darwin-aarch64-app': 'OpenBeats_aarch64.app.tar.gz',
  'darwin-x86_64-app': 'OpenBeats_x64.app.tar.gz',
  'linux-x86_64-appimage': 'OpenBeats_1.1.1_amd64.AppImage',
  'linux-x86_64-deb': 'OpenBeats_1.1.1_amd64.deb',
  'linux-x86_64-rpm': 'Synthra-1.1.1-1.x86_64.rpm',
};

function packages(skip?: string) {
  return REQUIRED_TARGETS.filter((target: string) => target !== skip).map((target: string) => ({
    target,
    file: FILES[target],
    signature: `sig-for-${target}`,
  }));
}

const input = (overrides: Record<string, unknown> = {}) => ({
  version: '1.1.1',
  build: 57,
  notes: 'Fixes',
  pubDate: '2026-12-02T18:00:00Z',
  baseUrl: BASE,
  packages: packages(),
  ...overrides,
});

describe('update feed', () => {
  it('builds version as core+build', () => {
    expect(buildFeed(input()).version).toBe('1.1.1+build.57');
  });

  it('maps every target and adds plain fallbacks', () => {
    const feed = buildFeed(input());
    for (const target of REQUIRED_TARGETS) {
      expect(feed.platforms[target]).toEqual({
        url: `${BASE}/${feedAssetName(FILES[target], 57)}`,
        signature: `sig-for-${target}`,
      });
    }
    expect(feed.platforms['windows-x86_64']).toEqual(feed.platforms['windows-x86_64-nsis']);
    expect(feed.platforms['darwin-aarch64']).toEqual(feed.platforms['darwin-aarch64-app']);
    expect(feed.platforms['darwin-x86_64']).toEqual(feed.platforms['darwin-x86_64-app']);
    expect(feed.platforms['linux-x86_64']).toEqual(feed.platforms['linux-x86_64-appimage']);
    expect(feed.notes).toBe('Fixes');
    expect(feed.pub_date).toBe('2026-12-02T18:00:00Z');
  });

  it('names assets uniquely per build', () => {
    expect(feedAssetName('OpenBeats_1.1.1_amd64.deb', 57)).toBe('b57-OpenBeats_1.1.1_amd64.deb');
  });

  it('refuses a partial feed', () => {
    expect(() => buildFeed(input({ packages: packages('linux-x86_64-rpm') }))).toThrow(
      /missing: linux-x86_64-rpm/,
    );
  });

  it('refuses an empty signature', () => {
    const broken = packages().map((p: { target: string }) =>
      p.target === 'darwin-x86_64-app' ? { ...p, signature: '  ' } : p,
    );
    expect(() => buildFeed(input({ packages: broken }))).toThrow(/signature/);
  });

  it('refuses build 0', () => {
    expect(() => buildFeed(input({ build: 0 }))).toThrow(/build/);
  });

  it('builds the GPUI feed from its own four packages', () => {
    const gpui = GPUI_TARGETS.map((target: string) => ({
      target,
      file: `synthra-gpui-${target}.gz`,
      signature: `sig-${target}`,
    }));
    const feed = buildFeed({ version: '1.1.2', build: 9, packages: gpui, targets: GPUI_TARGETS, fallbacks: {} });
    expect(Object.keys(feed.platforms).sort()).toEqual([...GPUI_TARGETS].sort());
    expect(feed.platforms['linux-x86_64'].url).toMatch(/\/b9-synthra-gpui-linux-x86_64\.gz$/);
    expect(() =>
      buildFeed({ version: '1.1.2', build: 9, packages: gpui.slice(1), targets: GPUI_TARGETS, fallbacks: {} }),
    ).toThrow(/missing/);
  });
});
