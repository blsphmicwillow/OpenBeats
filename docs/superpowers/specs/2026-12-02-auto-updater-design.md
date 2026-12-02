# Auto-updater design

Date: 2026-12-02. Status: draft for approval.

## Intent

Desktop users should always be on the newest tested build without doing
anything. When OpenBeats starts, it checks for an update, installs it and opens
again on the new build, on Windows, macOS (Apple silicon and Intel) and Linux.
Fixes must reach users even when the version number does not change. Anyone can
turn automatic installs off. The owner asked for "the safest, the fastest and
the most reliable way".

Also in scope: a Discord support link (`https://discord.gg/xQfQQCH443`).

## Goals

1. On launch, if automatic installs are on: check, download, verify the
   signature, install, relaunch. No clicks.
2. Every push to `main` produces an update, even without a version bump.
3. Every update is signature-verified against a public key built into the app.
   An unsigned or tampered package is never installed.
4. Users can turn automatic installs off in Settings → Updates; they then get
   the existing banner with an "Update and restart" button.
5. A launch that cannot reach GitHub, or finds no update, costs the user
   nothing: no delay, no message.
6. The app reopens itself after installing, on every platform.

## Non-goals

- Updating the browser (web) build. It is always current.
- Delta or partial downloads.
- Staged or percentage rollouts.
- Code-signing or notarising the macOS/Windows apps (a separate trust problem;
  the update signature is independent of it).

## Anti-goals (failure even if it "works")

- Restarting the app while someone is working on a beat.
- Installing anything whose signature does not verify.
- An update that crashes on launch leaving users stuck in a crash/update loop.
- A slow or unreachable GitHub blocking the app from opening.
- Downgrading anyone.

## Constraints found in the project

- Tauri v2 desktop app. Today `src-tauri/src/system_commands.rs` has a
  home-made checker and installer (`check_for_updates`, `perform_update`):
  silent install and relaunch on Windows and the AppImage, but it only opens
  the DMG on macOS and the package manager on deb/rpm, and it does **no
  signature verification** (it only checks that URLs point at this repo).
- `src-tauri/tauri.conf.json` already has a `plugins.updater` block with an
  empty `pubkey` and `bundle.createUpdaterArtifacts: false`. The updater plugin
  itself is not installed.
- Settings already have `autoCheckUpdates`, `updateRepo` and `dismissedUpdate`
  (`src/model/types.ts`). The launch check runs 1.5 s after start
  (`src/App.tsx`). A splash screen is shown at launch.
- Release CI (`.github/workflows/release.yml`) already builds all four
  platforms on every push to `main` and on `v*` tags; only tags publish a
  GitHub Release.
- GitHub's macOS runners are sometimes unavailable for 15+ minutes.
- deb and rpm installs are owned by the system package manager: replacing them
  needs administrator rights, so at most one password prompt is possible there.
- The signing private key can only be created by the repository owner and
  stored as a GitHub secret; it must never pass through chat or the repo.

## Approaches considered

- **A. Tauri's official updater plugin, plus build numbers (chosen).** CI signs
  update packages with the owner's key; the plugin verifies and installs them
  and swaps the app in place on every platform. A build number makes
  same-version fixes count as newer. Standard, widely deployed, least custom
  security code.
- **B. Extend the home-made updater.** Add our own signature check and a
  hand-written macOS app swap. No new dependency, but we would own the most
  security-sensitive and platform-specific code ourselves.
- **C. A hosted update service** (e.g. CrabNebula Cloud). Least code, but puts
  a third party and possibly cost between the project and its users.

The owner chose A ("the safest, the fastest and the most reliable way").

## Design

### Build numbers and "newer"

- Every Release-workflow run sets `OPENBEATS_BUILD=${{ github.run_number }}`.
  The Rust side reads it at compile time (`option_env!`, default `0` for local
  builds) and exposes it to the UI. The app shows it as
  `1.1.1 (build 57)` in Settings → Updates and in Help.
- The feed advertises versions as `<semver>+build.<n>`, e.g. `1.1.1+build.57`.
- The updater uses a custom version comparator: an update is newer when its
  semver core is greater, or the core is equal and its build number is
  greater. Never otherwise, so a feed can never downgrade anyone.
- Local/dev builds (build `0`) never auto-install. They can still check.

### The update feed

- One rolling GitHub release with the fixed tag `updates`, marked
  **pre-release** so `releases/latest` (the download page and the old checker)
  keeps pointing at real versions.
- Its assets: `latest.json` plus the signed updater packages and their `.sig`
  files for: Windows x64 (NSIS setup), macOS Apple silicon and Intel
  (`.app.tar.gz`), Linux x64 AppImage, deb and rpm.
- Endpoint built into the app:
  `https://github.com/blsphmicwillow/OpenBeats/releases/download/updates/latest.json`.
- The feed is published by **pushes to `main` only**, and only after all four
  platform builds succeed (all-or-nothing, so no platform gets a feed entry
  pointing at a missing file). If a macOS runner is cancelled, the feed simply
  waits for a re-run. Tag builds do not touch the feed (a tag is the same code
  as a `main` push and would only cause a redundant update).
- The publish job uploads the new packages first, then replaces `latest.json`
  last, so the feed never references files that are not there yet. Old
  packages are deleted after the new `latest.json` is in place.
- **Kill switch:** to stop a bad build reaching more people, the owner deletes
  `latest.json` from the `updates` release (or re-runs the workflow on a good
  commit). Apps that find no feed do nothing. This is documented in
  `docs/RELEASING.md`.
- If the signing secret is missing (forks, or before the owner sets it up), the
  build still produces installers, and the feed job is skipped with a warning.

### Signing

- The owner runs `npx tauri signer generate` once on their own machine, stores
  the private key and its password as the repository secrets
  `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and
  gives the **public** key to be committed as `plugins.updater.pubkey`.
- CI builds with `createUpdaterArtifacts: true` when the secret is present.
- The plugin rejects any package whose signature does not match the built-in
  public key. Losing the private key means a new key and one manual reinstall
  for users; this is documented for the owner.

### On the user's machine

Launch flow, desktop only, when **Install updates automatically** is on:

1. While the splash screen is up, ask the feed (timeout 8 s). No answer or no
   newer build: continue silently.
2. Newer build: download in the background with a small progress indicator in
   the hint bar. The app is fully usable meanwhile.
3. If the download and verification finish **before the user has changed
   anything** (no project edits, transport stopped, within the first ~20 s):
   install and relaunch immediately, showing "Updating OpenBeats…" with a
   progress bar.
4. Otherwise, never interrupt: show a banner "Update ready — restart to finish"
   with **Restart now**, and install automatically when the user quits (the app
   reopens only if the user chose Restart now; on quit it just installs).
5. Autosave runs before any install, so nothing in the open project is lost.

When automatic installs are **off**, the app still checks (if
"Automatic update checks" is on) and shows the existing banner, whose
**Update** button now uses the same signed path.

### Per platform

| Platform | Package | Install | Reopens |
| --- | --- | --- | --- |
| Windows x64 | NSIS setup (signed) | plugin, `installMode: "passive"` (small progress bar, no questions) | yes, by the installer |
| macOS Apple silicon / Intel | `.app.tar.gz` (signed) | plugin swaps the `.app` in place | yes, `relaunch()` |
| Linux AppImage | `.AppImage` (signed) | plugin replaces the file | yes, `relaunch()` (must re-exec the AppImage path, not the mounted binary) |
| Linux deb / rpm | `.deb` / `.rpm` (signed) | plugin installs with one admin password prompt | yes, `relaunch()` |

Users who installed with the MSI should also be updated. The builder must
confirm on a Windows runner whether the NSIS package cleanly replaces an MSI
install; if it does not, the feed also carries a signed MSI package and the app
picks the one matching how it was installed.

### Crash-loop guard

- Before installing, the app writes `update-pending.json` (from-build, to-build,
  time) in the app data folder.
- On the first launch of the new build, the app marks itself healthy once the
  main window has rendered and the audio engine started (or 15 s passed).
- If the new build fails to reach "healthy" twice in a row, automatic installs
  pause, and the next launch shows: "The last update had trouble starting.
  Automatic updates are paused" with a link to the download page and a
  "Report" link (GitHub issue + Discord).
- This cannot roll the binary back (the old one is gone), but it stops a bad
  build from being re-applied and makes the problem visible.

### Settings → Updates

- **Install updates automatically** (new, default on). Off: check and notify only.
- **Automatic update checks** (existing). Off: OpenBeats never contacts GitHub on
  its own; both options above are inert.
- **Check now**: if a newer build exists, offers **Update and restart**.
- Shows the installed version and build, last check time and result.
- The existing `updateRepo` field stays for the notify-only checker, but
  automatic installs always use the official feed and public key.

### What happens to the home-made updater

`perform_update` and its helpers stay only as the fallback when the signed feed
is not available yet (no public key configured). Once a public key is in the
config, the signed path is the only install path.

### Discord support

Add **Discord support** (`https://discord.gg/xQfQQCH443`) to: the Help menu,
Settings → Open source, the README "Community" section, `SUPPORT.md`, and the
GitHub "New issue" page (`.github/ISSUE_TEMPLATE/config.yml`). All new UI
strings are translated into the nine languages.

### Testing

- Unit: the version comparator (core vs build, equal, downgrade, malformed,
  build 0), feed JSON generation, crash-loop guard state machine, the "safe to
  restart now?" rule.
- CI: the feed-generation script runs on a dry run in PR checks; a signature
  round-trip test (sign a file with a throwaway key, verify with its pubkey).
- End-to-end per platform: install build N from the feed, publish build N+1,
  launch build N, confirm it installs N+1 and reopens. Done once on CI where
  possible (Linux AppImage, Windows) and documented as a manual check for
  macOS and deb/rpm.

## Decided by the owner

- Approach A (Tauri's official updater with signing).
- Every push to `main` is an update.
- Automatic installs can be turned off.
- The Discord link above.

## My calls (owner can change them)

- Apply only at launch or on quit, never mid-session without a click.
- Feed is all-or-nothing across the four platforms.
- Feed lives on a rolling pre-release tagged `updates`.
- Automatic installs default **on**.
- Windows uses the NSIS package in passive mode.
- Crash-loop guard pauses after two failed starts.

## Left to the builder

- Exact plugin versions (`tauri-plugin-updater`, `tauri-plugin-process`) and
  whether the pinned updater version supports deb/rpm natively; if not, keep
  the existing custom deb/rpm path but gate it on a verified signature
  (`minisign-verify` against the same public key).
- How the AppImage relaunch finds the AppImage path.
- The feed-generation script's language (Node or shell) and where it lives.
- UI wording beyond the strings quoted here, and the progress indicator's look.
