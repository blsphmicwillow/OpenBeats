# Mixer Folders and Strip Freeze Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Freeze a mixer strip to audio (CPU relief, same sound, fully reversible) in both engines, and organise strips into collapsible folders (GPU relief).

**Architecture:** Freeze state lives on `Strip.frozen`. A pure TypeScript module decides what can be frozen, what is stale and which channels go quiet. The desktop renders a freeze with the Rust engine by tapping the strip's post-insert, pre-fader signal while the real project plays offline. The browser renders the same tap with Web Audio. On playback both engines skip the frozen strip's channels and inserts and feed the frozen audio in at the post-insert point. Folders reuse `Strip.group` as a folder id plus `Project.mixerFolders`.

**Tech Stack:** React + Zustand + Vitest (TS), Rust `openbeats-audio` crate + Tauri 2.12 commands, Web Audio `OfflineAudioContext`.

**Spec:** `docs/superpowers/specs/2026-12-02-mixer-folders-and-freeze-design.md`

## Global Constraints

- `.obeats` stays backwards compatible: `Strip.frozen` and `Project.mixerFolders` are optional; old projects load unchanged, and `normalizeProject` fills `frozen: null`, `mixerFolders: []`.
- Freeze audio is stored as a 32-bit float WAV through `commitProcessedMedia` (src/store.ts).
- Freeze applies in Song mode only. In Pattern mode frozen strips play live.
- Tail = longest insert decay, capped at **10 s**. Use `freezeTailSeconds()` (Task 1): 1 s, plus each non-bypassed reverb/delay's decay or feedback time, capped at 10.
- v1 freezes only strips that channels feed directly. Not the master (id 0), not a strip that receives a route or send from another strip, and not a strip with a `clapPlugin` (decided by the builder; the spec allowed this).
- Every user-visible string goes through `t()` and is added to all 9 locales in `src/i18n/locales` (`src/i18n/coverage.test.ts` enforces this).
- Commits are authored `blsphmicwillow <69215725+blsphmicwillow@users.noreply.github.com>` with the session's `Co-Authored-By`/`Claude-Session` trailers. Never force-push.

### Builder decisions (refining "Left to the builder")

- **Post-insert entry point.** Frozen audio must not run through the inserts a second time. Web: `buildGraph` builds no effect nodes for an active frozen strip, so `strip.input` feeds the fader directly. Native: frozen strips get an empty `StripProcessor`, and the frozen frame is added to the strip's input in `MixerRuntime`.
- **Engine match.** `freezeEngine(project)` returns `'native'` when running in Tauri and `!projectHasAutomation(project)` (the same rule `play()` uses), otherwise `'web'`. A freeze whose `engine` differs from `freezeEngine(project)` counts as out of date. It still plays.
- **Fingerprint** is a synchronous FNV-1a 64-bit hex hash of canonical JSON (sorted keys). It only detects changes; no security role. The UI needs it synchronously.

## Review Focus

1. **Loop and seek during web playback.** A frozen strip must stay in time after a loop wrap or a playhead jump. Expect it to restart at the new position, never drift or double. Test in Task 6.
2. **Deleting things a freeze depends on.** Deleting the frozen strip's last channel, or the strip itself, must not crash playback or bounce. A frozen strip with no channels still plays its audio; deleting the strip drops the freeze. Test in Task 7.
3. **Missing frozen media.** A project opened on another machine may lack the media. Playback must fall back to live for that strip, with a toast, not silence. Test in Task 7.
4. **Undo across an async freeze.** If the user edits while a render runs, the freeze must apply to the current project as one undo step. Its fingerprint comes from the render-time project, so it is immediately marked out of date. Test in Task 7.
5. **Mute/solo of a frozen strip and of its channels.** Strip mute/solo stays live. Channel mute is baked in and changes the fingerprint. Test in Task 1 (fingerprint) and Task 4 (native fader still applies).

---

### Task 1: Freeze model and pure rules

**Files:**
- Create: `src/model/freeze.ts`
- Modify: `src/model/types.ts` (add `StripFreeze`, `Strip.frozen?`, `MixerFolder`, `Project.mixerFolders?`), `src/store.ts:185` `normalizeProject`
- Test: `src/model/freeze.test.ts`

**Interfaces:**
- Produces:
  - `interface StripFreeze { media_ref: MediaRef; sample_id: string; engine: 'native' | 'web'; fingerprint: string; frozen_at: number }`
  - `freezeBlocker(project: Project, stripId: number): FreezeBlocker | null`, where `FreezeBlocker = 'master' | 'no-channels' | 'is-bus' | 'clap-plugin'`
  - `freezeFingerprint(project: Project, stripId: number): string`
  - `activeFrozenStrips(project: Project, songMode: boolean): Set<number>`: ids with `frozen` set; empty when `!songMode`
  - `frozenChannelIds(project: Project, songMode: boolean): Set<string>`: channels whose `mixer` is in `activeFrozenStrips`
  - `isFreezeStale(project: Project, strip: Strip, engine: 'native' | 'web'): boolean`
  - `freezeTailSeconds(strip: Strip): number`
  - `freezeRenderProject(project: Project, stripId: number): Project`: a copy with only that strip's channels audible, the strip's `gain` 1, `pan` 0, `mute`/`solo` false, no sends, no automation, routed to master 0; other strips unchanged but fed nothing; `loop` false

- [ ] **Step 1: Write the failing tests** in `src/model/freeze.test.ts`:
  - `fingerprint changes on note, preset, channel param, channel mute, insert param, tempo, swing and arrangement edits`: build from `blankProject()`, assert `freezeFingerprint(edited, id) !== freezeFingerprint(base, id)` for each.
  - `fingerprint ignores strip fader, pan, strip mute/solo, sends, other strips and unrelated patterns`: assert equality.
  - `blocks master, bus, CLAP and channel-less strips`: `freezeBlocker(p, 0) === 'master'`; a strip only routed into → `'is-bus'`; a strip with `clapPlugin` → `'clap-plugin'`; no channel with `mixer === id` → `'no-channels'`; normal channel strip → `null`.
  - `pattern mode has no active freezes`: `activeFrozenStrips(p, false).size === 0`, and `frozenChannelIds(p, true)` contains exactly the channels routed to the frozen strip.
  - `stale when the engine differs`: `isFreezeStale(p, strip, 'web')` is true for a `native` freeze with a matching fingerprint.
  - `tail is 1 s plus effect decay, capped at 10`: a strip with no effects → 1; a reverb with a 30 s decay → 10.
  - `render project isolates the strip`: only that strip's channels are unmuted, the strip has `gain 1, pan 0, sends [], automation [], route 0`, and the input project is not mutated.
  - `normalizeProject fills frozen null and mixerFolders []` (old JSON without the keys).
- [ ] **Step 2:** `npx vitest run src/model/freeze.test.ts`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** `src/model/freeze.ts` and the type and normalisation changes. The fingerprint inputs are those the spec lists. Keep only patterns that hold notes for the strip's channels, and only clips of those patterns. Hash with FNV-1a 64 (BigInt) over `JSON.stringify` with sorted keys. Effect decay param names come from `src/audio/effects.ts`.
- [ ] **Step 4:** Run the same test file, then `npx tsc -p tsconfig.app.json --noEmit`. Expected: PASS, no type errors.
- [ ] **Step 5: Commit** `feat(freeze): strip freeze model and rules`.

### Task 2: Mixer folders model and store actions

**Files:**
- Create: `src/model/mixerFolders.ts`
- Modify: `src/store.ts` (actions plus layout save/apply at `:1609`/`:1629`)
- Test: `src/model/mixerFolders.test.ts`

**Interfaces:**
- Produces pure functions (each returns a new `Project`):
  - `createFolder(p, name: string, color: string): { project: Project; id: string }`
  - `renameFolder(p, id, name)`, `recolorFolder(p, id, color)`, `setFolderCollapsed(p, id, collapsed: boolean)`
  - `deleteFolder(p, id)`: its strips get `group: ''`
  - `moveStripToFolder(p, stripId, folderId | '')`
  - `setFolderMute(p, id, mute: boolean)` and `setFolderSolo(p, id, solo: boolean)`: write each member strip's own `mute`/`solo`
  - `folderOf(p, strip): MixerFolder | null` (legacy `group` labels with no folder object return `null`, and their strips appear under "No folder")
- Store actions, each one undo step: `createMixerFolder(name, color, stripIds?: number[])`, `renameMixerFolder`, `recolorMixerFolder`, `toggleMixerFolder(id)`, `deleteMixerFolder`, `moveStripToFolder`, `setMixerFolderMute`, `setMixerFolderSolo`.
- Layouts: `collapsedGroups` now stores folder ids of collapsed folders. Applying a layout sets `MixerFolder.collapsed` for listed ids and keeps the old per-strip behaviour for legacy labels.

- [ ] **Step 1: Write the failing tests:** create plus move puts the strip's `group` at the folder id; delete moves strips to `''` and removes the folder; rename/recolor/collapse change only that folder; folder mute sets every member's `mute` and no other strip's; the master (id 0) cannot be moved into a folder (no-op); a layout round trip restores collapsed folders.
- [ ] **Step 2:** `npx vitest run src/model/mixerFolders.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** the module and the store actions. Use the same undo-commit path as `updateStrip`.
- [ ] **Step 4:** Run the test, then `npx vitest run`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(mixer): folders model and actions`.

### Task 3: Rust — extract `ProjectGraph`, add the pre-fader tap and extra strip input

Behaviour-preserving refactor so the live callback and the offline freeze render run the same code.

**Files:**
- Create: `src-tauri/crates/openbeats-audio/src/project_graph.rs` (export it in `lib.rs`)
- Modify: `src/engine.rs` (`CallbackState` fields `sequencer`, `strip_pools`, `strip_processors`, `strip_automation`, `strip_frames`, `mixer_runtime` move into `graph: Option<ProjectGraph>`; `next_frame` lines ~331–412; `apply_command` `Play`), `src/mixer_runtime.rs`
- Test: in-file `#[cfg(test)]` modules of both files

**Interfaces:**
- `MixerRuntime::strip_index(&self, id: usize) -> Option<usize>`
- `MixerRuntime::add_input(&mut self, index: usize, frame: (f32, f32))`: added to that strip's source on the next `process` and cleared afterwards; no allocation
- `MixerRuntime::pre_fader(&self, index: usize) -> (f32, f32)`: that strip's post-plugin, post-delay, pre-gain signal from the last `process`
- `pub struct ProjectGraph` with:
  - `new(project: PlaybackProject, sample_rate: f32, plugin_inserts: Vec<(usize, PluginProcessor)>) -> Self`
  - `next_frame(&mut self, triggers: &mut Vec<Trigger>, fallback: &mut VoicePool) -> (f32, f32)`: voices, strips and mixer only; audio clips, click, tone, chime and master chain stay in `engine.rs`
  - `sequencer(&self) -> &Sequencer` and `sequencer_mut(&mut self) -> &mut Sequencer`
  - `mixer(&self) -> Option<&MixerRuntime>`

- [ ] **Step 1: Write the failing tests:** `add_input_reaches_master_and_clears` (one call feeds exactly one frame); `pre_fader_ignores_gain_and_mute` (a strip with `gain 0.5`, `mute true` reports the unscaled dry signal); `project_graph_matches_previous_callback_output`. The last renders 2 s of a two-channel test song through `ProjectGraph` and through a copy of the pre-refactor frame loop kept in the test. It asserts every sample equal; delete the copy after the test passes.
- [ ] **Step 2:** `cargo test -p openbeats-audio mixer_runtime project_graph`. Expected: FAIL.
- [ ] **Step 3: Implement.** Store `drys: Vec<(f32, f32)>` and `extra: Vec<(f32, f32)>` sized at construction.
- [ ] **Step 4:** `cargo test -p openbeats-audio`, then `cargo clippy -p openbeats-audio -- -D warnings`. The realtime allocation test in `mixer_runtime.rs` must still pass. Expected: all PASS.
- [ ] **Step 5: Commit** `refactor(audio): ProjectGraph shared by callback and offline render`.

### Task 4: Rust — frozen playback and offline freeze render

**Files:**
- Create: `src-tauri/crates/openbeats-audio/src/freeze.rs`
- Modify: `src/sequencer.rs` (`PlaybackProject.frozen_strips`), `src/project_graph.rs`
- Test: `freeze.rs` tests

**Interfaces:**
- Consumes: Task 3's `ProjectGraph`, `MixerRuntime::add_input`, `pre_fader`
- Produces:
  - `#[derive(Deserialize, Serialize, Clone, Debug)] pub struct FrozenStrip { pub strip_id: usize, pub media_hash: String, pub media_ext: String, #[serde(skip)] pub samples: Arc<Vec<f32>>, #[serde(skip)] pub sample_rate: u32, #[serde(skip)] pub channels: u16 }`
  - `PlaybackProject.frozen_strips: Vec<FrozenStrip>` (`#[serde(default)]`)
  - `pub fn frozen_frame(strip: &FrozenStrip, position_steps: f32, bpm: f32, out_rate: f32) -> (f32, f32)`: linear interpolation, 0 outside the audio, frame 0 = song step 0
  - `pub fn render_strip_pre_fader(project: PlaybackProject, strip_id: usize, sample_rate: f32, tail_seconds: f32) -> Result<Vec<f32>, String>`: interleaved stereo. Plays the whole song (`start_step 0`, loop off) through `ProjectGraph` and collects `pre_fader(index)` each frame for `steps / steps_per_second + tail` seconds. It errors if the strip is missing or a CLAP insert sits on it.
- In `ProjectGraph`: channels whose `mixer` is a frozen strip id trigger no voices and get an empty `StripProcessor`. Each frame, every frozen strip's `frozen_frame` goes to `add_input` at the sequencer position.

- [ ] **Step 1: Write the failing tests:**
  - `frozen_playback_matches_live`: render the pre-fader tap for strip 1 of a test song (two channels on strip 1 with an EQ and compressor insert, one channel on strip 2, strip 1 sending to strip 3). Play the song live and then with `frozen_strips = [that render]` at the same rate. Assert the master outputs match within `1e-5` for every frame.
  - `frozen_channels_trigger_no_voices`: no active voices in strip 1's pool after 1 s.
  - `frozen_strip_fader_and_sends_still_apply`: frozen strip `gain 0.5` halves its contribution; its send still reaches strip 3.
  - `frozen_frame_resamples_and_silences_outside`: a 44.1 kHz source read at 48 kHz is interpolated, and is zero beyond its end.
  - `render_rejects_missing_strip_and_clap`.
- [ ] **Step 2:** `cargo test -p openbeats-audio freeze`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** `cargo test -p openbeats-audio` and clippy. Expected: PASS.
- [ ] **Step 5: Commit** `feat(audio): frozen strips in native playback and offline freeze render`.

### Task 5: Tauri command and TS native bridge

**Files:**
- Modify: `src-tauri/src/audio_commands.rs` (new `render_freeze` command; generalise `attach_playlist_media` to also decode `frozen_strips`), `src-tauri/src/lib.rs` (register), `src/lib/nativeAudio.ts`, `src/store.ts` `startNativeFromSnapshot` (cache frozen media like clip media)
- Test: `src/lib/nativeAudio.test.ts`, the Rust test in `audio_commands.rs` if it has a test module, otherwise covered by Task 4

**Interfaces:**
- Rust: `#[tauri::command] async fn render_freeze(state: State<AudioState>, project_data: String, strip_id: usize, tail_seconds: f32) -> Result<tauri::ipc::Response, String>`. Runs in `spawn_blocking`. The sample rate is the open engine's, or 48 000 if no engine is open. Returns float WAV bytes via `export::wav_bytes(samples, rate, 2, 32)`.
- TS:
  - `buildPlaybackSnapshot(project, songMode, startStep)` adds `frozen_strips: { strip_id, media_hash, media_ext }[]` for `activeFrozenStrips(project, songMode)` and drops notes and inserts of `frozenChannelIds`
  - `renderNativeFreeze(project: Project, stripId: number): Promise<Uint8Array>`: sends `buildPlaybackSnapshot(freezeRenderProject(project, stripId), true, 0)`

- [ ] **Step 1: Write the failing tests:** a snapshot of a song with strip 2 frozen lists `frozen_strips` with the frozen media hash and `wav` extension, and has no notes or inserts for strip 2's channels. In Pattern mode the snapshot has no `frozen_strips` and keeps the notes.
- [ ] **Step 2:** `npx vitest run src/lib/nativeAudio.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement** both sides.
- [ ] **Step 4:** Run the vitest file, then `cargo build -p openbeats` and `cargo clippy -p openbeats -- -D warnings`. Expected: PASS and clean.
- [ ] **Step 5: Commit** `feat(freeze): native render command and snapshot`.

### Task 6: Web Audio — render, live playback, bounce

**Files:**
- Create: `src/audio/frozenTransport.ts`
- Modify: `src/audio/export.ts` (`renderStripPreFader`; both song renderers honour freezes), `src/audio/engine.ts` (`buildGraph(ctx, project, frozen: Set<number> = new Set())`; `topologyKey` includes frozen ids; `sync(project, songMode)`), `src/store.ts` `tick()` (skip `frozenChannelIds`; call `advanceFrozen`) and `stop()`
- Test: `src/audio/frozenTransport.test.ts`, `src/audio/offlineExport.test.ts`

**Interfaces:**
- `renderStripPreFader(project: Project, stripId: number, opts: { sampleRate?: number; tailSeconds: number }): Promise<AudioBuffer>`: uses `freezeRenderProject` and the existing `scheduleStripInput` plus effect chain into `destination`, with no fader stage
- `buildGraph`: for a strip in `frozen`, create no effect nodes, so `input` connects straight to `fader`
- `frozenTransport.ts`:
  - `planFrozenStart(step: number, lastStep: number | null): 'continue' | 'restart'` (pure; `restart` unless `step === lastStep + 1`)
  - `advanceFrozen(ctx, project, step: number, when: number, stepSec: number)`: on restart, stops old sources and starts one `AudioBufferSourceNode` per active frozen strip into `engine.stripInput(id)` at offset `step * stepSec`
  - `stopFrozen()`
- Bounce: both `renderSongToBuffer` and `renderSongToBufferWithPlugins` pass `activeFrozenStrips(project, true)`, skip frozen channels' events and start each frozen buffer at 0 into the strip input. The plugin path feeds the frozen buffer as `incoming` and builds no effects.

- [ ] **Step 1: Write the failing tests:** `planFrozenStart` returns `continue` for consecutive steps and `restart` for a loop wrap (0 after 63), a seek, and the first step (`lastStep null`). In `offlineExport.test.ts`, with the existing OfflineAudioContext test setup: bouncing a project whose strip is frozen to a known buffer contains that buffer (scaled by the fader) and no voice for that strip's channels. Freezing then bouncing equals bouncing live within `1e-4` RMS.
- [ ] **Step 2:** `npx vitest run src/audio`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** `npx vitest run`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(freeze): Web Audio freeze render, playback and bounce`.

### Task 7: Store actions — freeze, unfreeze, refreeze, convert to audio

**Files:**
- Modify: `src/store.ts`
- Test: `src/store.freeze.test.ts` (render functions mocked; storage the same way as existing store tests)

**Interfaces:**
- `freezeEngine(project: Project): 'native' | 'web'`
- `freezeStrip(stripId: number): Promise<boolean>`: checks `freezeBlocker`, blocks re-entry with `ui.freezing: number | null`, puts progress in `hint()`, renders with the engine's function, then `commitProcessedMedia(audio, '<strip name> (frozen).wav')`. Then one undo commit setting `frozen` with the render-time fingerprint. Refreeze uses the same action.
- `freezeFolder(folderId: string): Promise<number>`: freezes members in sequence and returns how many froze
- `unfreezeStrip(stripId: number): void`: one undo commit setting `frozen: null`
- `convertFreezeToAudio(stripId: number): void`: adds an `AudioClip` with the frozen media at tick 0 on a new Playlist track named after the strip, and unfreezes; one undo step
- Playback guard: before playing, a strip whose frozen media is unavailable (no `getSampleBuffer(sample_id)` and `getSample(media_ref)` returns null) is treated as live for this play, and toasts `'Frozen audio for “{name}” is missing — playing it live'`

- [ ] **Step 1: Write the failing tests:**
  - freeze then undo restores the project deep-equal to before; unfreeze then undo restores the freeze
  - an edit during the render still yields one freeze undo step, and `isFreezeStale` is true right after
  - a blocked strip toasts and renders nothing
  - convert-to-audio adds one clip whose `media_ref` equals the freeze's and clears `frozen`
  - deleting the frozen strip's only channel leaves the freeze playable and `freezeBlocker` reports `no-channels` (Refreeze disabled)
  - missing media falls back to live with the toast
- [ ] **Step 2:** `npx vitest run src/store.freeze.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** `npx vitest run`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(freeze): freeze, unfreeze, refreeze and convert actions`.

### Task 8: Mixer and Channel Rack UI

**Files:**
- Modify: `src/components/Mixer.tsx` (strip menu at `:451`, strip row at `:516`, meter at `:625`), `src/components/ChannelRack.tsx`, `src/ui/Meter.tsx` (`active` prop), `src/styles.css`, all 9 locale files
- Test: `scripts/qa-fit.mjs` still passes; add `scripts/qa-freeze.mjs` (Playwright, same launch pattern as qa-fit)

**Behaviour (spec "Folders UI" / "Freeze UI"):**
- Strip context menu:
  - **Freeze** (disabled with the reason from `freezeBlocker`), **Unfreeze**, **Refreeze** (only when stale), **Convert to audio**
  - **Move to folder ▸** New folder… / each folder / No folder
- Strips are grouped by folder in project order. A folder header shows a colour chip, the name (double-click to rename), ▸/▾, **M**, **S**, ❄ (freeze/unfreeze all) and a delete item in its context menu.
- Collapsed folder: member strips render in the existing collapsed form, and `<Meter active={false}>` cancels its rAF loop.
- Frozen strip: ❄ badge, `.strip.frozen` tint, insert slots read-only with "Frozen — unfreeze to edit", meter inactive, plus an "Out of date — refreeze" badge when stale.
- Channel Rack: ❄ next to channels whose strip is frozen.

- [ ] **Step 1:** Write `scripts/qa-freeze.mjs`. It loads the dev server, routes a demo channel to strip 1, right-click → Freeze, then waits for the ❄ badge. It edits a note in that channel and expects "Out of date". It moves strip 2 into a new folder, collapses it, and asserts the strip has `.collapsed` and the meter element stops updating its style for 500 ms. It exits non-zero on any failure.
- [ ] **Step 2:** `npm run dev` (restart before the run, see the HMR note), then `node scripts/qa-freeze.mjs`. Expected: FAIL.
- [ ] **Step 3: Implement** the UI and the locale strings.
- [ ] **Step 4:** `node scripts/qa-freeze.mjs`, `npm run qa:fit`, `npx vitest run`, `npm run build`. Expected: all pass.
- [ ] **Step 5: Commit** `feat(mixer): folder headers and freeze UI`.

### Task 9: Docs, full verification, land

**Files:** `CHANGELOG.md` (Unreleased → "Mixer"), `README.md` (Features → Studio; Engine split table rows for freeze), `ROADMAP.md` (mark folders and freeze done), the spec's Status line set to "Implemented"

- [ ] **Step 1:** Write the docs.
- [ ] **Step 2:** Run `npx vitest run`, `npx tsc -p tsconfig.app.json --noEmit`, `npm run build`, `cargo test --workspace`, `cargo clippy --workspace -- -D warnings` and `npm run qa:fit`. Expected: all green.
- [ ] **Step 3:** Request the final whole-branch review (superpowers:requesting-code-review) and fix the findings.
- [ ] **Step 4:** Push `feat/mixer-folders-freeze` and open a PR. When all CI checks are green, fast-forward `main` under the owner's account (merge, not force).
