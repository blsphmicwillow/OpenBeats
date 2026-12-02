# Auto-updater Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** OpenBeats desktop updates itself on launch from a signed feed published by every push to `main`, reopens on the new build on Windows, macOS (both) and Linux, can be turned off, and links to Discord for support.

**Architecture:** CI stamps each build with `OPENBEATS_BUILD` (the workflow run number), signs Tauri updater packages with the owner's key and publishes `latest.json` to a rolling pre-release tagged `updates`. In the app, Rust owns all update work through `tauri-plugin-updater` behind five OpenBeats commands (the webview gets no updater permission); a custom comparator treats `X.Y.Z+build.N` as newer by semver core, then build. The React side only decides *when* to install (never mid-session without a click) and shows progress.

**Tech Stack:** Tauri 2.12, `tauri-plugin-updater` 2.14 (deb/rpm via pkexec, per-installer targets `{os}-{arch}-{bundle}`, `version_comparator`), `semver`, React 18 + Zustand, Vitest, GitHub Actions, `gh` CLI.

**Spec:** `docs/superpowers/specs/2026-12-02-auto-updater-design.md`

## Global Constraints

- Feed URL: `https://github.com/blsphmicwillow/OpenBeats/releases/download/updates/latest.json`
- Feed release tag: `updates`, always a **pre-release**.
- Feed version string: `<semver>+build.<n>`; build `0` (local builds) never auto-installs.
- Feed published only by pushes to `refs/heads/main`, only when all four platform builds succeeded, only when secret `TAURI_SIGNING_PRIVATE_KEY` is set. Upload packages first, `latest.json` last, prune unreferenced assets after.
- Secrets: `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Never committed, never echoed.
- Restart without a click only if: elapsed since launch ≤ 20 000 ms, no project edits, transport stopped. Otherwise banner + install on quit.
- Crash-loop guard pauses auto-installs after **2** failed starts of a new build; healthy = window rendered and audio started, or 15 s passed.
- Windows `installMode: "passive"`.
- New setting `autoInstallUpdates`, default `true`. Existing `autoCheckUpdates` off ⇒ no network, no installs.
- Discord URL: `https://discord.gg/xQfQQCH443`.
- Every new UI string goes through `t()` and gets de, es, fr, it, pt-BR, nl, pl, ja, zh-CN entries (locale coverage test enforces it).
- Commit trailer on every commit:
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and `Claude-Session: https://claude.ai/code/session_01DPg6zyAiToUTrtPvdyUN7Z`.

## Review Focus

1. **Offline or GitHub rate-limited at launch** → app opens normally, no toast, no delay. (Task 5 test `launch flow stays silent when the check fails`.)
2. **Feed advertises an older or equal build, or a malformed version** → never installs. (Task 1 tests.)
3. **Download finishes after the user started working** → no restart; banner appears; install happens on quit. (Task 5 `canRestartNow` tests.)
4. **New build crashes on start twice** → auto-installs pause and the next launch says so. (Task 3 health tests.)
5. **Repo without the signing secret (forks, today's repo)** → CI still builds installers, feed job skipped, app falls back to the existing notify/legacy path. (Task 2 workflow guard + Task 4 `signed_feed=false` path.)

---

## File Structure

| File | Responsibility |
| --- | --- |
| `src-tauri/src/updater/mod.rs` | Commands, plugin wiring, pending-update state, exit hook |
| `src-tauri/src/updater/compare.rs` | Pure: build number, version parsing, `is_newer` |
| `src-tauri/src/updater/health.rs` | Pure crash-loop state machine + JSON file wrapper |
| `src-tauri/build.rs` | `rerun-if-env-changed=OPENBEATS_BUILD` |
| `scripts/updateFeed.mjs` | Pure feed builder + CLI used by CI |
| `src/lib/updateFeed.test.ts` | Tests for the feed builder |
| `src/lib/autoUpdate.ts` | Launch orchestration, `canRestartNow`, native command wrappers |
| `src/lib/autoUpdate.test.ts` | Tests for the above |
| `src/components/UpdateBanner.tsx` | Ready / paused / installing states |
| `src/components/SettingsDialog.tsx` | Updates tab controls, Discord row |
| `.github/workflows/release.yml` | Build stamping, signing, feed job |
| `docs/RELEASING.md` | Key setup, kill switch |

---

### Task 1: Build numbers and the version comparator (Rust)

**Files:**
- Create: `src-tauri/src/updater/compare.rs`, `src-tauri/src/updater/mod.rs` (only `pub mod compare;` for now)
- Modify: `src-tauri/build.rs`, `src-tauri/src/lib.rs` (add `mod updater;`), `src-tauri/Cargo.toml` (add `semver = "1"`)

**Interfaces:**
- Produces: `pub fn app_build() -> u64` (parses `option_env!("OPENBEATS_BUILD")`, default 0); `pub fn split_build(v: &semver::Version) -> (semver::Version /*core, no pre/build*/, u64 /*build.N or 0*/)`; `pub fn is_newer(current: &semver::Version, current_build: u64, remote: &semver::Version) -> bool`.

- [ ] **Step 1: Write failing tests in `compare.rs` `#[cfg(test)]`**

```rust
#[test] fn newer_core_wins() { assert!(is_newer(&v("1.1.1"), 57, &v("1.2.0+build.3"))); }
#[test] fn same_core_higher_build_wins() { assert!(is_newer(&v("1.1.1"), 57, &v("1.1.1+build.58"))); }
#[test] fn same_core_same_or_lower_build_loses() {
    assert!(!is_newer(&v("1.1.1"), 57, &v("1.1.1+build.57")));
    assert!(!is_newer(&v("1.1.1"), 57, &v("1.1.1+build.12")));
}
#[test] fn older_core_never_wins_even_with_huge_build() { assert!(!is_newer(&v("1.2.0"), 1, &v("1.1.9+build.9999"))); }
#[test] fn missing_or_malformed_build_counts_as_zero() {
    assert_eq!(split_build(&v("1.1.1+build.x")).1, 0);
    assert_eq!(split_build(&v("1.1.1")).1, 0);
    assert!(!is_newer(&v("1.1.1"), 5, &v("1.1.1")));
}
#[test] fn app_build_defaults_to_zero_without_env() { if option_env!("OPENBEATS_BUILD").is_none() { assert_eq!(app_build(), 0); } }
```
(`v(s)` = `semver::Version::parse(s).unwrap()`.) Build 0 never auto-installing is enforced by `updater_check` in Task 4, not by `is_newer`.

- [ ] **Step 2: Run** `cd src-tauri && cargo test -p openbeats --lib updater::compare` → FAIL (not defined).
- [ ] **Step 3: Implement** the three functions. Ordering: compare core (major, minor, patch) first; equal core ⇒ compare build numbers; pre-release remotes are never newer.
- [ ] **Step 4: Run** the same command → PASS. Also `cargo check -p openbeats --lib` clean.
- [ ] **Step 5: Commit** `feat(updater): build numbers and same-version update ordering`.

### Task 2: Feed builder and CI publishing

**Files:**
- Create: `scripts/updateFeed.mjs`, `src/lib/updateFeed.test.ts`
- Modify: `.github/workflows/release.yml`, `vitest.config.ts` only if `scripts/` import needs allowing (it should not)

**Interfaces:**
- Produces (JS): `export function buildFeed({ version, build, notes, pubDate, baseUrl, packages }) → { version: string, notes: string, pub_date: string, platforms: Record<string, { url: string, signature: string }> }` where `packages` is `Array<{ target: Target, file: string, signature: string }>` and `Target` ∈ `'windows-x86_64-nsis' | 'windows-x86_64-msi' | 'darwin-aarch64-app' | 'darwin-x86_64-app' | 'linux-x86_64-appimage' | 'linux-x86_64-deb' | 'linux-x86_64-rpm'`. Also `export const REQUIRED_TARGETS` (all seven) and `export function feedAssetName(file, build)` → `b<build>-<file>`.
- CLI: `node scripts/updateFeed.mjs --dir <dir> --version <v> --build <n> --out <dir>` scans `<dir>` for packages + `.sig`, copies them to `<out>` under `feedAssetName`, writes `<out>/latest.json`. Exits 1 listing missing targets.

- [ ] **Step 1: Write failing tests** `src/lib/updateFeed.test.ts`:
  - `builds version as core+build`: `buildFeed({version:'1.1.1', build:57, …}).version === '1.1.1+build.57'`.
  - `maps every target and adds plain fallbacks`: platforms contain all seven targets plus `windows-x86_64` (→ nsis), `darwin-aarch64`, `darwin-x86_64`, `linux-x86_64` (→ appimage); URLs are `${baseUrl}/b57-<file>`.
  - `refuses a partial feed`: one target missing ⇒ throws `/missing: linux-x86_64-rpm/`.
  - `refuses an empty signature` ⇒ throws `/signature/`.
  - `refuses build 0` ⇒ throws.
- [ ] **Step 2: Run** `npx vitest run src/lib/updateFeed.test.ts` → FAIL.
- [ ] **Step 3: Implement** `scripts/updateFeed.mjs`. CLI file matching: NSIS `*-setup.exe`, MSI `*.msi`, macOS `OpenBeats_aarch64.app.tar.gz` / `OpenBeats_x64.app.tar.gz` (CI renames them, see Step 5), AppImage `*.AppImage`, deb `*.deb`, rpm `*.rpm`; each needs `<file>.sig`.
- [ ] **Step 4: Run** tests → PASS.
- [ ] **Step 5: Edit `release.yml`:**
  - Job `build`: `env: OPENBEATS_BUILD: ${{ github.run_number }}`, plus `TAURI_SIGNING_PRIVATE_KEY` / `_PASSWORD` from secrets on the build step.
  - Build step: when the key is non-empty, add `--config '{"bundle":{"createUpdaterArtifacts":true}}'` to `npm run desktop:build`.
  - New step "Collect updater packages" (if key set): copy each produced updater package and its `.sig` into `updater/`; on macOS rename `*.app.tar.gz(.sig)` to `OpenBeats_${arch}.app.tar.gz(.sig)` with arch `aarch64`/`x64` from the matrix; upload artifact `updater-${{ matrix.artifact }}`.
  - New job `update-feed`: `if: github.ref == 'refs/heads/main'`, `needs: build`, guard step exits 0 with `::warning::` when `secrets.TAURI_SIGNING_PRIVATE_KEY` is empty. Download `updater-*` artifacts merged, run the CLI with `--version` from `package.json` and `--build ${{ github.run_number }}`, ensure release exists: `gh release view updates || gh release create updates --prerelease --title "Auto-update feed" --notes "Machine-maintained feed for the in-app updater. Not a release; download installers from the latest version release."`, `gh release upload updates out/b*-* --clobber`, then `gh release upload updates out/latest.json --clobber`, then delete assets of `updates` not in `out/`.
  - Windows passive mode: in `src-tauri/tauri.conf.json` set `plugins.updater.windows.installMode = "passive"` and `endpoints` to the feed URL (Task 4 owns the plugin registration).
- [ ] **Step 6: Verify** `python3 -c "import yaml;yaml.safe_load(open('.github/workflows/release.yml'))"` and a local CLI dry run on a fixture dir with fake files → writes `latest.json`, exit 0; remove one `.sig` → exit 1.
- [ ] **Step 7: Commit** `ci(updater): sign updater packages and publish the update feed from main`.

### Task 3: Crash-loop guard (Rust)

**Files:**
- Create: `src-tauri/src/updater/health.rs`

**Interfaces:**
- Produces: `#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)] pub struct Health { pub pending_to: Option<u64>, pub from: Option<u64>, pub failed_starts: u32, pub paused: bool }`; `impl Health { pub fn record_install(&mut self, from: u64, to: u64); pub fn on_startup(&mut self, current: u64); pub fn mark_healthy(&mut self, current: u64); pub fn resume(&mut self); }`; `pub fn load(path: &Path) -> Health` (missing/corrupt ⇒ default); `pub fn save(path: &Path, h: &Health) -> std::io::Result<()>` (write temp + rename). `pub const FAILED_STARTS_TO_PAUSE: u32 = 2;`

Semantics: `on_startup(current)` — if `pending_to == Some(current)` increment `failed_starts` (it is reset by `mark_healthy`); if it reaches 2 set `paused`. If `pending_to` is some other build (install did not happen), clear pending. `mark_healthy(current)` with `pending_to == Some(current)` clears pending and `failed_starts`.

- [ ] **Step 1: Failing tests:** `healthy_update_clears_pending`, `two_failed_starts_pause`, `one_failed_start_does_not_pause`, `install_that_never_happened_is_forgotten`, `resume_unpauses_and_clears`, `corrupt_file_loads_default` (write `"{nope"` to a temp file).
- [ ] **Step 2: Run** `cargo test -p openbeats --lib updater::health` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(updater): pause automatic installs after a build fails to start twice`.

### Task 4: Updater commands (Rust) and plugin wiring

**Files:**
- Modify: `src-tauri/Cargo.toml` (`tauri-plugin-updater = "2.14"`), `src-tauri/src/lib.rs` (register plugin, manage `UpdaterState`, call `updater::on_startup`, add commands to `invoke_handler`, run-event exit hook), `src-tauri/src/updater/mod.rs`, `src-tauri/tauri.conf.json` (pubkey stays `""` until the owner provides it).

**Interfaces:**
- Consumes: Task 1 `app_build`, `split_build`, `is_newer`; Task 3 `Health`, `load`, `save`.
- Produces Tauri commands (all `async`, return `Result<_, String>`):
  - `updater_status() -> UpdaterStatus { version: String, build: u64, signed_feed: bool, paused: bool, ready: Option<AvailableUpdate> }`
  - `updater_check() -> Option<AvailableUpdate { version: String /* core */, build: u64, notes: String, date: Option<String> }>` — `None` when `signed_feed` is false, build is 0, paused, or nothing newer.
  - `updater_download() -> AvailableUpdate` — emits event `openbeats://update-progress` `{ downloaded: u64, total: Option<u64> }`; keeps the `Update` + bytes in `UpdaterState`.
  - `updater_install(restart: bool) -> ()` — requires downloaded bytes; `health.record_install(app_build(), remote_build)`, save, `update.install(bytes)`, then `app.restart()` when `restart`, else `app.exit(0)`. (Windows: the plugin exits the app and the installer relaunches it.)
  - `updater_arm_install_on_quit(armed: bool) -> ()`; on `RunEvent::ExitRequested` with armed + bytes ⇒ `record_install` + `install` without restart.
  - `updater_mark_healthy() -> ()`; `updater_resume() -> ()` (clears pause).
- `signed_feed` = updater plugin config has a non-empty `pubkey`.

- [ ] **Step 1: Write a failing unit test** for the pure helper `fn signed_feed_from_config(value: &serde_json::Value) -> bool` (`{"pubkey":""}` ⇒ false, `{"pubkey":"dW50cnVzdGVk..."}` ⇒ true, missing ⇒ false).
- [ ] **Step 2: Run** `cargo test -p openbeats --lib updater::` → FAIL.
- [ ] **Step 3: Implement** commands and wiring. Build the updater with `app.updater_builder().version_comparator(move |current, remote| is_newer(&current, app_build(), &remote.version)).timeout(Duration::from_secs(8)).build()`. Health file: `app_data_dir()/update-health.json`. Startup: `on_startup(app_build())` in `setup`.
- [ ] **Step 4: Run** unit tests → PASS; `cargo check -p openbeats --lib` and `cargo check -p openbeats --lib --target x86_64-apple-darwin`… (type-check only; full builds happen in CI).
- [ ] **Step 5: Commit** `feat(updater): signed in-app updates behind OpenBeats commands`.

### Task 5: Launch flow, settings and UI (React)

**Files:**
- Create: `src/lib/autoUpdate.ts`, `src/lib/autoUpdate.test.ts`
- Modify: `src/model/types.ts` (`Settings.autoInstallUpdates: boolean`; `UIState.autoUpdate: AutoUpdateState`), `src/model/defaults.ts`, `src/store.ts` (normalise setting, initial UI state, `runAutoUpdate()` action), `src/App.tsx` (launch: native ⇒ `runAutoUpdate`, web ⇒ existing `checkUpdates(true)`; mark healthy after audio ready or 15 s), `src/components/UpdateBanner.tsx`, `src/components/HintBar.tsx` (download %), `src/components/SettingsDialog.tsx` (Updates tab), `src/i18n/locales/*.ts`.

**Interfaces:**
- Consumes: Task 4 commands via `nativeInvoke`.
- Produces: `export type AutoUpdatePhase = 'idle' | 'checking' | 'downloading' | 'ready' | 'installing' | 'paused' | 'error'`; `export interface AutoUpdateState { phase: AutoUpdatePhase; version?: string; build?: number; progress?: number /*0..1*/; error?: string }`; `export function canRestartNow(input: { elapsedMs: number; edits: number; playing: boolean }): boolean`; `export async function runLaunchUpdate(deps: LaunchDeps): Promise<AutoUpdatePhase>` where `LaunchDeps` injects `status, check, download, install, arm, now, edits, playing, setState` so it is testable without Tauri.

- [ ] **Step 1: Failing tests** in `autoUpdate.test.ts`:
  - `canRestartNow` true at `{elapsedMs: 19_999, edits: 0, playing: false}`; false at 20_001, at `edits: 1`, at `playing: true`.
  - `installs and restarts when ready early` (fake deps, download resolves at 5 s ⇒ `install(true)` called, phase `'installing'`).
  - `arms install-on-quit when the user started working` (edits 3 ⇒ `arm(true)`, no install, phase `'ready'`).
  - `stays silent when the check fails` (check rejects ⇒ phase `'idle'`, `setState` never receives `'error'`).
  - `does nothing when signed feed is off or paused` (status `signed_feed:false` ⇒ check not called; `paused:true` ⇒ phase `'paused'`).
  - `respects autoInstallUpdates=false` (check runs, no download, phase `'idle'` with `version` set so the banner can offer it).
- [ ] **Step 2: Run** `npx vitest run src/lib/autoUpdate.test.ts` → FAIL.
- [ ] **Step 3: Implement** `autoUpdate.ts`, then wire store/App/UI:
  - Banner: `ready` ⇒ "Update ready — restart to finish" + **Restart now** (`install(true)`); `paused` ⇒ "The last update had trouble starting. Automatic updates are paused." + **Download page** + **Resume** (`updater_resume`); `installing` ⇒ full-window overlay "Updating OpenBeats…" with progress. Autosave (`saveNow` / existing autosave action) before any `install`.
  - Settings → Updates: toggle "Install updates automatically" (`autoInstallUpdates`), installed "Version {version} (build {build})", existing check toggle; **Check now** offers **Update and restart** when a signed update is found.
  - Notify-only (`autoInstallUpdates` false, or the user dismissed nothing): the banner's **Update** button runs `download` then `install(true)` through the same signed path.
  - Legacy fallback: when `signed_feed` is false, keep today's `checkUpdates` + `perform_update` path unchanged.
  - Translate every new string (9 locales).
- [ ] **Step 4: Run** `npm run typecheck && npm test` → all PASS (locale coverage included).
- [ ] **Step 5: Browser check** (dev server, mocked native) that the banner states render; screenshot.
- [ ] **Step 6: Commit** `feat(updater): update on launch, restart only when safe, settings toggle`.

### Task 6: Discord support link

**Files:** `src/lib/version.ts` (`export const DISCORD_URL = 'https://discord.gg/xQfQQCH443'`), `src/components/TopBar.tsx` (Help menu item "Discord support" → `openExternal`), `src/components/SettingsDialog.tsx` (Open source row), `README.md` (Community), `SUPPORT.md`, `.github/ISSUE_TEMPLATE/config.yml` (first contact link, name "Discord support", about "Chat with the community and the developers."), locales.

- [ ] **Step 1:** Add the link everywhere above; translate "Discord support" and the Settings row label.
- [ ] **Step 2: Verify** `npm run typecheck && npm test && npm run docs:check`; YAML parses.
- [ ] **Step 3: Commit** `feat: Discord support link`.

### Task 7: Docs, full verification, land on main

**Files:** `docs/RELEASING.md` (key generation: `npx tauri signer generate -w ~/.tauri/openbeats.key`, add the two secrets, commit the public key to `plugins.updater.pubkey`; kill switch: delete `latest.json` from the `updates` release; key loss), `README.md` (Updates section), `CHANGELOG.md` (Unreleased entry).

- [ ] **Step 1:** Write the docs.
- [ ] **Step 2: Full local verification:** `npm run typecheck`, `npm test`, `npm run build`, `npm run docs:check`, `cargo test -p openbeats-audio --lib`, `cargo test -p openbeats --lib`, `cargo check -p openbeats --lib --target x86_64-apple-darwin` and `--target aarch64-apple-darwin` and `x86_64-pc-windows-msvc` where the toolchain allows (desktop crate needs platform SDKs; if it cannot cross-check, CI covers it).
- [ ] **Step 3:** Push branch, dispatch PR checks (`gh api -X POST …/workflows/pr.yml/dispatches -f ref=feat/auto-updater`), wait for all nine jobs green (re-run cancelled macOS jobs).
- [ ] **Step 4:** Fast-forward `main` to the branch and push. Confirm the Release run on `main` builds all four platforms and that the `update-feed` job is **skipped with the missing-secret warning** (expected until the owner adds the key).
- [ ] **Step 5:** Hand the owner the key-setup steps from `docs/RELEASING.md`.
