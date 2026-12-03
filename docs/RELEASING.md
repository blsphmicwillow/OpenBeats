# Releasing OpenBeats

Everything below happens on a branch, in a pull request, or in a workflow
dispatch run. Nothing here creates a tag or publishes a GitHub Release: that is a
separate, explicit decision made after testers sign off.

## 1. Land the code

- Work on a branch, open a PR, keep it small enough to review.
- Required checks: `npm run typecheck`, `npm test`, `npm run build`,
  `cargo test -p openbeats-audio --lib`, `cargo check -p openbeats --lib`, and the
  **Audio smoke** job. The `web` and `desktop` jobs must be green on
  `ubuntu-22.04` and `windows-latest`.
- `npm run docs:check` must pass. It enforces that `package.json`,
  `src/lib/version.ts`, `CHANGELOG.md`, `README.md` and `docs/INSTALL.md` all agree
  on the version and on the installer asset names.

## 2. Bump the version (no tag yet)

Update, all to the same version:

- `package.json` and `package-lock.json`
- `src/lib/version.ts` (`APP_VERSION`)
- `src/lib/changelog.ts` (newest entry first)
- `CHANGELOG.md`
- `src-tauri/tauri.conf.json`
- `src-tauri/Cargo.toml`, `src-tauri/crates/openbeats-audio/Cargo.toml`,
  `src-tauri/crates/openbeats-clap-helper/Cargo.toml`
- `README.md`, `docs/INSTALL.md`, `docs/PLUGINS.md`, `docs/BUILDING.md`,
  `plugins/README.md`

Then run `npm run docs:check` and `cargo check -p openbeats-audio` (the second one
refreshes `Cargo.lock`).

## 3. Build a release candidate

Trigger the Release workflow by hand (`workflow_dispatch`) on the release branch.
It builds Linux, Windows and macOS installers and uploads them as workflow
artifacts without creating a release. Report the run URL and the artifact names to
testers.

The release job in that workflow is tag-gated and does nothing on a dispatch run.

## 4. Tester gate

Nothing ships until real hardware confirms it. For an audio release that means at
least one PipeWire and one PulseAudio machine on Linux plus a Windows machine,
with the Test tone verdict, project playback, sample preview and the settings
dialog read back to us. Any failure is diagnosed from the Stream health row, Last
error, the opened-output log line and `pactl`/`aplay` output, fixed on the branch,
and rebuilt as a new candidate.

### Checking a capture on a test machine

When a tester reports "the meters move but I hear nothing", record the sink and
measure it rather than guessing. On PulseAudio or PipeWire with the Pulse bridge:

```bash
pactl load-module module-null-sink sink_name=smoke     # or use the real sink
parec --device=smoke.monitor --file-format=wav /tmp/capture.wav &
# play the test tone, then stop the recording
node scripts/wav-rms.mjs /tmp/capture.wav 0.001
```

The script prints peak and RMS and exits non-zero below the threshold. It is also
used by the Linux live-capture check in `.github/workflows/pr.yml`, which starts
PulseAudio with a null sink, verifies that CPAL enumerates and opens the ALSA
Pulse bridge, and requires captured RMS of at least `0.001`. The offline render
remains a separate cross-platform check.

## 5. Shipping

Only after the gate passes, and only with explicit approval:

1. Create the tag from the reviewed commit and push it.
2. The Release workflow publishes the artifacts for that tag.
3. Verify the release page and the `releases/latest` response. The in-app update
   checker reads `/releases/latest` and ignores drafts and pre-releases, so a
   pre-release tag does not notify stable users; a pre-release stays invisible to
   them until a normal release exists.

### Arch package checksums

`packaging/arch/PKGBUILD` pins `sha256sums` for the AppImage. Those hashes cannot
be known before the release assets exist, so they are **not** guessed here:

1. Publish the release.
2. Download the AppImage for the published version.
3. Replace the `sha256sums` line with the real hash.
4. Regenerate `.SRCINFO` (`makepkg --printsrcinfo > .SRCINFO`) and open the PR.

The checks in the Release workflow assert that the package metadata declares the
ALSA bridge (`pipewire-alsa` / `libasound2-plugins`), the GStreamer plugins and a
PulseAudio-compatible server, so a packaging edit that drops them fails the build
instead of shipping a silent app.

## Experimental: the no-libva AppImage

The release job uploads `openbeats-linux-nolibva` only when its repack **and**
its verification both pass. It is not the default artifact: `openbeats-linux`
holds the normal AppImage, deb and RPM, and it is what users are pointed at.

The stripped image exists because the bundler has no exclusion option and some
machines ship an AppImage whose `usr/lib/libva*` shadows the host copy, which
makes ALSA lavrate fail with `undefined symbol: va_fool_postp`. The step unpacks
the AppImage, removes `libva*`, repacks with `appimagetool` and checks that the
payload, desktop entry, GStreamer plugins and update information survive. FFmpeg
and the GStreamer VA-API plugins still *link* libva; that is expected and they
resolve the host copy.

The step is `continue-on-error`, so a failed repack or verification never fails
the release; the artifact is simply not uploaded. Run 43201415073 failed its
verification at `the repacked AppImage lost its update information`, which is now
a warning plus a skipped upload.

## Automatic updates (signed feed)

Every push to `main` builds all four platforms and, once signing is set up,
publishes signed update packages plus `latest.json` to the rolling pre-release
tagged **`updates`**. Installed apps read
`https://github.com/blsphmicwillow/OpenBeats/releases/download/updates/latest.json`
on launch. Each build is stamped with `OPENBEATS_BUILD` (the workflow run
number) and advertised as `<version>+build.<n>`, so a fix with no version bump
still reaches everyone. Version tags (`v*`) publish the downloadable installers
and do not touch the feed.

The feed's version comes from `src-tauri/tauri.conf.json`, the version Tauri
stamps into the installers, and `npm run docs:check` fails if it drifts from
`package.json`. Each publish keeps the two previous builds' packages, so a
download that started against an older feed still completes.

### One-time setup (the repository owner, on your own computer)

1. Generate the key pair. Choose a password when asked and keep both safe:

   ```bash
   npx @tauri-apps/cli signer generate -w ~/.tauri/openbeats-updater.key
   ```

2. In GitHub → Settings → Secrets and variables → Actions, add:
   - `TAURI_SIGNING_PRIVATE_KEY`: the full contents of `~/.tauri/openbeats-updater.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the password you chose
3. Put the **public** key (the contents of `~/.tauri/openbeats-updater.key.pub`)
   into `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`, and merge that
   change to `main`.

The next push to `main` publishes the first feed. Apps built before the public
key was committed cannot verify signed updates, so everyone installs that first
signed build once by hand; after that, updates are automatic.

Never commit or share the private key. If it is lost or leaked, generate a new
pair, replace the secrets and the public key, and tell users to reinstall once.

### Stopping a bad update (kill switch)

Delete `latest.json` from the `updates` release (Releases → *Auto-update feed* →
delete the asset). Apps that find no feed do nothing. Then push a fix, or re-run
the Release workflow on a good commit to publish a new feed.

### What users get

- On launch: check, background download, signature check, install, reopen.
- Already working (edited, playing or more than 20 s in): a **Restart now**
  banner; the update installs on quit.
- A build that fails to start twice pauses automatic installs and says so.
- Settings → Updates → **Install updates automatically** turns it off.
