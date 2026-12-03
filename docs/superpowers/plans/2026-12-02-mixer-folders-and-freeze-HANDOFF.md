# Handoff — mixer folders and strip freeze (2026-12-02)

For the next agent taking over. Read this, then the spec and plan below.

## Where things are

- Repo: `blsphmicwillow/OpenBeats`. Working branch: **`feat/mixer-folders-freeze`** (pushed, up to date).
- Spec (approved by the owner): `docs/superpowers/specs/2026-12-02-mixer-folders-and-freeze-design.md`
- Plan (approved; owner chose **native/inline execution**): `docs/superpowers/plans/2026-12-02-mixer-folders-and-freeze.md`
- Skill flow: `superpowers:executing-plans` with TDD. The ledger was local at
  `.superpowers/sdd/2026-12-02-mixer-folders-and-freeze/progress.md` (git-ignored, so it won't be in a fresh clone). Its contents are below.

## Progress (9 tasks)

| Task | State | Commit |
|---|---|---|
| 1 Freeze model and rules (`src/model/freeze.ts`, types, `normalizeProject`) | done, 8 tests | `fa912c5` |
| 2 Mixer folders model and store actions (`src/model/mixerFolders.ts`, store, layouts) | done, 7 tests; full suite 30 files / 162 tests green | `cc9a20b` |
| 3 Rust: extract `ProjectGraph`, `MixerRuntime::add_input` / `pre_fader` / `strip_index` | **next** | — |
| 4 Rust: frozen playback and `render_strip_pre_fader` | todo | — |
| 5 Tauri `render_freeze` command and TS snapshot `frozen_strips` | todo | — |
| 6 Web Audio: `renderStripPreFader`, `buildGraph(frozen)`, `frozenTransport.ts`, bounce | todo | — |
| 7 Store: freeze/unfreeze/refreeze/convert, `freezeEngine`, missing-media fallback | todo | — |
| 8 Mixer and Channel Rack UI, 9 locales, `scripts/qa-freeze.mjs` | todo | — |
| 9 Docs, full verification, final whole-branch review by a fresh reviewer, PR, merge when CI is green | todo | — |

Task 3 BASE commit: `cc9a20b`.

## Rulings made so far (carry them forward)

- Task 1: Freeze ignores solo on channels outside the frozen strip. The render clears solos, and playback skips the strip's channels. A frozen strip only goes quiet through its own strip mute/solo. Cost if wrong: soloing another channel no longer silences a frozen strip.
- Task 1: The fingerprint excludes channel name/color and song length. Cost if wrong: minimal.
- Task 2: Added the helpers `collapsedFolderIds`, `restoreCollapsedFolders` and `folderMembers`. Store actions apply the pure functions via `patchProject`, one undo step each.
- Plan-level builder decisions are listed in the plan's "Builder decisions" section: frozen audio enters post-insert, a freeze is rendered by the engine that will play it, and the fingerprint is FNV-1a.

## Key code facts for Tasks 3–7

- Native data path (`src-tauri/crates/openbeats-audio/src/engine.rs`, `CallbackState::next_frame`, ~lines 331–412):
  - Per-channel `VoicePool` → per-channel `StripProcessor` (each channel gets a copy of its strip's inserts via `nativeInserts` in `src/lib/nativeAudio.ts`) → `gain_at` automation → `MixerRuntime::process(frames)` (`mixer_runtime.rs`).
  - Playlist audio clips bypass the mixer and go to master via `render_audio_clips`.
- Native playback is used only when `!projectHasAutomation(project)` (`store.play`). Otherwise Web Audio plays.
- Native media: `attach_playlist_media` in `src-tauri/src/audio_commands.rs` decodes cached files by hash. TS uploads missing media in `startNativeFromSnapshot` (`src/store.ts`) via `nativeCachePlaylistMedia`.
- Web: `buildGraph` in `src/audio/engine.ts` (strip input → effects → fader → panner → mute → analyser → post). Live step scheduling is `tick()` in `src/store.ts`. Offline renderers are `renderSongToBuffer` and `renderSongToBufferWithPlugins` in `src/audio/export.ts`.
- Media commit helper: `commitProcessedMedia(audio, name)` in `src/store.ts`. Pattern to follow for async render plus one undo step: `processAudioClip`.

## Rules the owner set (must keep)

- Commit and push as `blsphmicwillow <69215725+blsphmicwillow@users.noreply.github.com>`. End messages with:
  ```
  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
  Claude-Session: https://claude.ai/code/session_01DPg6zyAiToUTrtPvdyUN7Z
  ```
- Never force-push. Merge `main` into the branch instead of rebasing.
- Land on `main` only after CI is green.
- Never generate or handle the updater **private** signing key. Only the public key, already in `src-tauri/tauri.conf.json`, is shared.
- The 1.1.1 announcement text is private; never post it.
- `gh` GraphQL is blocked; use `gh api repos/...` REST. Open PRs with `gh api repos/blsphmicwillow/OpenBeats/pulls -f ...`.

## Other open items

- **Signed update feed:** release run `46997502806` finished green on every platform, but the feed step **skipped** with "Signing is not set up". The pubkey is committed, so the repo secret `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) is missing. The owner must add both under Settings → Secrets and variables → Actions; the next push to `main` then publishes the `updates` release. Kill switch: delete `latest.json` from that release.
- Deferred updater minors (not done):
  - the double-download race
  - the 15 s health heuristic
  - no Report link or last-check time
  - English-only toasts
  - the feed reads its version from package.json
  - old packages are pruned immediately
- Main-branch protection steps were given to the owner to apply themselves; not confirmed.
- Already done this session on `main`: the README FAQ was replaced with "What is new in 1.1.1?" and the Platforms badge anchor fixed (`7edad32`).
