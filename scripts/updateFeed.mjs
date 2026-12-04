#!/usr/bin/env node
/**
 * Builds the in-app updater feed (`latest.json`) from signed Tauri updater
 * packages. CI runs it on every push to main; see .github/workflows/release.yml.
 *
 *   node scripts/updateFeed.mjs --dir updater --version 1.1.1 --build 57 --out feed
 *
 * With --gpui it builds `latest-gpui.json` for the GPUI app instead, from the
 * gzip-compressed executables `synthra-gpui-<os>-<arch>.gz` (+ .sig).
 *
 * The feed is all-or-nothing: every target below must have a package and a
 * signature, or nothing is written and the script exits 1. Packages are copied
 * to <out> under build-unique names (b<build>-<file>) so a new feed never
 * points at an older build's file.
 */
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const FEED_BASE_URL = 'https://github.com/blsphmicwillow/OpenBeats/releases/download/updates';

/** `{os}-{arch}-{installer}` names, as tauri-plugin-updater 2.14 looks them up. */
export const REQUIRED_TARGETS = [
  'windows-x86_64-nsis',
  'windows-x86_64-msi',
  'darwin-aarch64-app',
  'darwin-x86_64-app',
  'linux-x86_64-appimage',
  'linux-x86_64-deb',
  'linux-x86_64-rpm',
];

/** Plain `{os}-{arch}` keys for installs whose bundle type is unknown. */
const FALLBACKS = {
  'windows-x86_64': 'windows-x86_64-nsis',
  'darwin-aarch64': 'darwin-aarch64-app',
  'darwin-x86_64': 'darwin-x86_64-app',
  'linux-x86_64': 'linux-x86_64-appimage',
};

/** Which package file belongs to which target. */
const MATCHERS = {
  'windows-x86_64-nsis': (name) => name.endsWith('-setup.exe'),
  'windows-x86_64-msi': (name) => name.endsWith('.msi'),
  'darwin-aarch64-app': (name) => name === 'OpenBeats_aarch64.app.tar.gz',
  'darwin-x86_64-app': (name) => name === 'OpenBeats_x64.app.tar.gz',
  'linux-x86_64-appimage': (name) => name.endsWith('.AppImage'),
  'linux-x86_64-deb': (name) => name.endsWith('.deb'),
  'linux-x86_64-rpm': (name) => name.endsWith('.rpm'),
};

/** The GPUI app's packages: one compressed executable per `{os}-{arch}`. */
export const GPUI_TARGETS = ['linux-x86_64', 'windows-x86_64', 'darwin-aarch64', 'darwin-x86_64'];

const gpuiMatcher = (target) => (name) => name === `synthra-gpui-${target}.gz`;

export function feedAssetName(file, build) {
  return `b${build}-${basename(file)}`;
}

export function buildFeed({
  version,
  build,
  notes = '',
  pubDate,
  baseUrl = FEED_BASE_URL,
  packages,
  targets = REQUIRED_TARGETS,
  fallbacks = FALLBACKS,
}) {
  if (!/^\d+\.\d+\.\d+$/.test(String(version ?? ''))) {
    throw new Error(`invalid version: ${version}`);
  }
  if (!Number.isInteger(build) || build < 1) {
    throw new Error(`invalid build number: ${build} (local builds must not publish)`);
  }
  const byTarget = new Map(packages.map((p) => [p.target, p]));
  const missing = targets.filter((target) => !byTarget.has(target));
  if (missing.length) throw new Error(`incomplete feed, missing: ${missing.join(', ')}`);

  const platforms = {};
  for (const target of targets) {
    const pkg = byTarget.get(target);
    if (!pkg.signature || !String(pkg.signature).trim()) {
      throw new Error(`empty signature for ${target}`);
    }
    platforms[target] = {
      url: `${baseUrl}/${feedAssetName(pkg.file, build)}`,
      signature: String(pkg.signature).trim(),
    };
  }
  for (const [plain, target] of Object.entries(fallbacks)) platforms[plain] = platforms[target];

  return {
    version: `${version}+build.${build}`,
    notes,
    pub_date: pubDate ?? new Date().toISOString(),
    platforms,
  };
}

function scan(dir, gpui = false) {
  const names = readdirSync(dir);
  const packages = [];
  for (const target of gpui ? GPUI_TARGETS : REQUIRED_TARGETS) {
    const file = names.find(gpui ? gpuiMatcher(target) : MATCHERS[target]);
    if (!file) continue;
    const sigName = `${file}.sig`;
    if (!names.includes(sigName)) throw new Error(`no signature file for ${file}`);
    packages.push({ target, file, signature: readFileSync(join(dir, sigName), 'utf8') });
  }
  return packages;
}

function cli(argv) {
  const arg = (flag) => {
    const i = argv.indexOf(flag);
    return i >= 0 ? argv[i + 1] : undefined;
  };
  const dir = arg('--dir');
  const out = arg('--out');
  if (!dir || !out) throw new Error('usage: updateFeed.mjs [--gpui] --dir <in> --version <x.y.z> --build <n> --out <dir> [--notes <text>]');
  const build = Number.parseInt(arg('--build') ?? '', 10);
  const gpui = argv.includes('--gpui');
  const packages = scan(dir, gpui);
  const feed = buildFeed({
    version: arg('--version'),
    build,
    notes: arg('--notes') ?? '',
    packages,
    ...(gpui ? { targets: GPUI_TARGETS, fallbacks: {} } : {}),
  });
  mkdirSync(out, { recursive: true });
  for (const pkg of packages) copyFileSync(join(dir, pkg.file), join(out, feedAssetName(pkg.file, build)));
  writeFileSync(join(out, gpui ? 'latest-gpui.json' : 'latest.json'), `${JSON.stringify(feed, null, 2)}\n`);
  console.log(`update feed ${feed.version}: ${packages.length} packages → ${out}`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  try {
    cli(process.argv.slice(2));
  } catch (error) {
    console.error(`updateFeed: ${error.message}`);
    process.exit(1);
  }
}
