# OpenBeats handover

Repo: `blsphmicwillow/OpenBeats`. Stack: Tauri 2 + React + Zustand (`useApp` in `src/store.ts`), Rust audio crate `src-tauri/crates/openbeats-audio`.

## The user's standing rules

- **Branches and PRs:**
  - One branch per feature and one PR per feature.
  - Merge only when all 9 CI checks are green.
  - Merge by REST squash: `gh api -X PUT repos/blsphmicwillow/OpenBeats/pulls/N/merge -f merge_method=squash`.
  - GraphQL is unavailable; use `gh api` REST only. Never force-push.
- **Commits:**
  - Commit with `git -c user.name=blsphmicwillow -c user.email=69215725+blsphmicwillow@users.noreply.github.com commit`.
  - Every commit message ends with:
    ```
    Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
    Claude-Session: https://claude.ai/code/session_01DPg6zyAiToUTrtPvdyUN7Z
    ```
- **PR bodies:**
  - Sections: Summary / Scope / Verification / Screenshots / Notes.
  - End with `🤖 Generated with [Claude Code](https://claude.com/claude-code)`, a blank line, then the session URL.
- **Prohibitions:**
  - Never generate or handle the updater private signing key.
  - Don't post the 1.1.1 announcement.
  - No model identifiers in commits or PRs.
  - All work must be original; never recreate another product's assets.
  - No `npx -y` downloads.
- **The user said "no G4".** Stop building roadmap features (G4). The finished G4 branches below are **unmerged, and no PRs exist for them**. Ask the user whether to land them before doing anything with them.

## Verify before every push

```bash
npx tsc -b --pretty false        # not tsc --noEmit -p .
npx vitest run
npm run build
npm run docs:check
npm run changelog:sync           # after every CHANGELOG.md edit; a drift test checks it
```

- **Rust:**
  - Run `cd src-tauri/crates/openbeats-audio && cargo test --offline -q`.
  - `engine.rs` tests only run with `--features device`.
  - Run `rustfmt --edition 2021 --check` on edited files only; other files have old fmt diffs, and CI doesn't run fmt.
- **Browser QA:**
  1. Start the dev server: `npx vite --port 3000`.
  2. Run `QA_CHROMIUM=/opt/pw-browsers/chromium node scripts/qa-*.mjs`.
  - `window.openbeats` is the store.

## i18n (13 locales)

- Locales: de, es, fr, it, ja, nl, pl, pt-BR, pt-PT, ru, tr, zh-CN, ko. Files are in `src/i18n/locales/*.ts`.
- `src/i18n/coverage.test.ts` fails if any literal `t('…')` string is missing from any locale. Its output lists the missing keys.
- Code outside components translates with `translate(get().settings.language, key, vars)`.
- To add strings, run `python3 <scratchpad>/add-i18n.py file.json`, where the file looks like `{ "English key": { "de": "...", ..., "ko": "..." } }`. The scratchpad may be gone; if so, append entries to each locale file by hand.

## State right now

### Landing (G2 tutorial and G3 languages): in progress, automated

| PR | Branch | State |
|---|---|---|
| [#56](https://github.com/blsphmicwillow/OpenBeats/pull/56) | `feat/tutorial-refresh` | Rewritten guided tour. Web, Linux and Windows CI green. The macOS jobs keep getting **cancelled for lack of runners** (not a code failure). A background job is rerunning them and will squash-merge. |
| [#57](https://github.com/blsphmicwillow/OpenBeats/pull/57) | `feat/more-languages` | Adds pt-PT, Russian, Turkish and Korean. Verified (277 tests). It is stacked on #56 and shows #56's diff until #56 merges. A background chain then merges main into it, pushes, and lands it. |

- **If the background jobs died:** check `gh api repos/blsphmicwillow/OpenBeats/pulls/56 --jq .merged`.
- **If cancelled macOS jobs need a rerun:** `gh api -X POST repos/blsphmicwillow/OpenBeats/actions/runs/<RUN>/rerun-failed-jobs`. This returns 403 while the run is still in progress; wait and retry.
- **After a squash merge, update the next stacked branch:**
  1. Run `git merge origin/main`.
  2. If it conflicts and `git diff origin/main origin/<merged-branch>` is empty, resolve with `git checkout --ours -- .`, then commit.
  3. Verify, push, and wait for green CI.

### Fix branch, unmerged

- `fix/topbar-fit`: the top bar overflowed at 1024–1919 px; this fixes it. It's a bug fix, not G4, so it should land after #57 the same way.

### G4 branches: finished, pushed, NO PR (user said "no G4", so ask first)

They are stacked in this order. Each one includes the ones before it.

1. `feat/follow-actions`: Session view follow actions plus capture to Playlist. **It also fixes context-menu submenus.** They never rendered before; the Piano roll Quantize and Arpeggiate flyouts were dead. If G4 is dropped, extract that fix (`src/components/ContextMenu.tsx`) on its own.
2. `feat/step-chance`: chance, ratchets and conditions per step. The Rust sequencer now applies swing and sub-step offsets (`pending` triggers), so native playback matches Web Audio and export.
3. `feat/track-folders`: Playlist folders. Track move and delete now also move audio clips and Session columns (`src/model/tracks.ts`).
4. `feat/project-bundle`: `.obeatspack` collect and save, plus relink missing media. Reopened projects decode audio clips immediately (`loadProjectMedia`).
5. `feat/midi-capture`: the ⟲ button writes the last phrase played without recording (`src/model/midiCapture.ts`).
6. `feat/groove-extract`: extract a groove from notes or an audio clip, and apply it or presets (`src/model/groove.ts`). Nested menu flyouts keep going left once flipped.

All six have tests, QA scripts (`scripts/qa-*.mjs`), CHANGELOG and README entries, and 13-locale translations. All of them depend on `feat/more-languages`.

### Paused G4 work (not committed)

- A CPU/DSP-load meter is in `git stash` as "wip cpu meter (G4, paused)", from branch `feat/cpu-meter`.
- What it has: Rust `dsp_load` / `dsp_peak` in `EngineSnapshot` and 2 tests.
- What it lacks: no UI yet, and the JS `EngineSnapshot` type isn't updated.

## Other notes

- The default keymap binds `c` to the metronome, so QWERTY note input skips `c`.
- A stray file `/f13.json` exists at the filesystem root. Deleting it was blocked; it's harmless.
- About 16 dependabot PRs (#17–#36) are open and untouched.

## Release 1.1.2 (user asked: "release 1.1.2 as a patch version")

- Branch `release/1.1.2` (commit `609f638`, stacked on `fix/topbar-fit`):
  - bumps every version file and `Cargo.lock` to 1.1.2;
  - turns the Unreleased notes into `## 1.1.2 - 2026-12-03`, generated into `src/lib/changelog.ts` with `parseUnreleased`;
  - rewrites the README "What is new" FAQ;
  - verified: 277 tests pass and `docs:check` reports version 1.1.2.
- It contains no G4 features.
- Order: #56 (tutorial) → #57 (languages) → `fix/topbar-fit` PR → `release/1.1.2` PR → tag.
- A background chain in the old session did this. It merges main in (stopping on conflicts), verifies, opens the PRs, reruns cancelled macOS jobs, and squash-merges.
- Finally it tags the merged release commit:
  ```bash
  git tag -a v1.1.2 <merge_commit_sha> -m "OpenBeats 1.1.2"
  git push origin v1.1.2
  ```
  That tag triggers `.github/workflows/release.yml`, which builds Linux, Windows and macOS and publishes the GitHub Release.
- If the chain died, do those steps by hand. Check first that `v1.1.2` doesn't already exist: `git ls-remote --tags origin v1.1.2`.
- After it publishes:
  - verify the release page and `releases/latest`;
  - update the Arch `PKGBUILD` sha256 (see `docs/RELEASING.md`).
- Do **not** post an announcement.
