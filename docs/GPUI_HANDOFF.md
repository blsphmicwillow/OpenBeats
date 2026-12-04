# GPUI port: handoff

This is where the GPUI port stands and what to do next. It is written for
whoever picks the work up next, person or agent. Read it together with
`docs/GPUI_PORT.md`, which explains the plan and how to run the app. The
parity table in that file is out of date; the lists below replace it.

Last updated 2026-12-04 on `feat/gpui-port` (after the automation editor, `63bb4d3`).
An earlier handoff named commit `bc60198`; no such commit exists on any branch
or on GitHub, so ignore that reference.

## The goal, in the owner's words

- "finish the GPUI port"
- "i dont want you to change how it looked like just port it to GPUI, the ui
  needs the same styling as before"
- "I want a 1:1 copy of the past look"
- "do all of that while maintaining the current style as inspo"

In short: the GPUI app must look like the React/web app. New features follow
the same visual language: tokens, `.tbtn`, mini-selects, popups and 9.5–11 px
labels.

## Branches and pull requests

- Work happens on **`feat/gpui-port`**. It holds 45 commits that are not on
  `main` and is up to date with `main` (it already contains #60 and #65–#70).
- There is an older stacked chain of open PRs, each based on the one before:
  - [#61](https://github.com/blsphmicwillow/OpenBeats/pull/61) `feat/gpui-foundation` → `main`
  - [#62](https://github.com/blsphmicwillow/OpenBeats/pull/62) `feat/gpui-editors` → #61
  - [#63](https://github.com/blsphmicwillow/OpenBeats/pull/63) `feat/gpui-export` → #62
  - [#64](https://github.com/blsphmicwillow/OpenBeats/pull/64) `feat/gpui-note-tools` → #63

  `feat/gpui-port` builds on top of that chain.

### Repository rules

- Commit as `blsphmicwillow <69215725+blsphmicwillow@users.noreply.github.com>`.
- Open PRs with the REST API (`gh api repos/.../pulls`), not GraphQL.
- The PR body has these sections: Summary / Scope / Verification /
  Screenshots / Notes.
- Merge only when CI is green, with a squash merge:
  `gh api -X PUT repos/blsphmicwillow/OpenBeats/pulls/N/merge -f merge_method=squash`.
- Never force-push.
- **Never generate, request or handle the updater's private signing key.**
- Do not post announcements.
- Write implementations yourself.

## Layout

```
src-tauri/crates/openbeats-app/      the GPUI app (bin `openbeats-gpui`) + lib `openbeats_app`
  src/*.rs                           lib: model, playback, render, media, effects, i18n …
  src/ui/*.rs                        GPUI views (one `Studio` entity; views are `impl Studio` blocks)
  tests/*.rs                         lib tests (fixtures in tests/fixtures/demo.obeats)
  assets/i18n, assets/i18n-gpui      web dictionaries + GPUI-only strings (13 languages)
  assets/icons/*.svg                 icon set
src-tauri/crates/openbeats-audio/    native engine (shared with Tauri): cpal, sequencer, mixer
src/                                 the React app: the reference for look and behaviour
```

### Key parts of the UI code

- `ui/app.rs`: the `Studio` state, actions, `TextTarget` (one-line text
  entry), `Drag`/`ValueTarget` (knob and fader drags), and the main `Render`.
- `ui/shell.rs`: the top bar, menus (`Menu`, `MenuAction`,
  `menu_items`/`run_menu`), tabs and the Changelog tab.
- `ui/style.rs`: theme tokens. `tok::ACCENT()` and the others are
  **functions** that read the live palette, so themes can switch at runtime.
  The file also has the widget helpers: `btn`, `btn_primary`,
  `btn_ghost_small`, `tbtn*`, `icon`, `knob_face`, `vgrad`, `mix` and `alpha`.
- `ui/rack.rs`: shared helpers `popup`, `menu_row`, `mini_select` and
  `select_w`.
- `ui/detach.rs`: opens the Mixer or Piano roll in its own window, and holds
  the shared `drag_tracker`.

### GPUI pitfalls

- Never call `cx.open_window` or `window.remove_window()` from inside a
  `Studio` update; use `cx.defer`. The new window renders immediately and
  reads `Studio`, which causes a double-lease panic. Removing a window that is
  still dispatching its own click does nothing.
- `StyledText` wraps only when its parent has a definite width. In a flex row,
  give columns `flex_1().min_w_0()`. The Changelog tab is the worked example.
- The first frame of a debug build on the CPU renderer takes about 30 s on a
  text-heavy view. It is not a hang.

## Build, test and look at it

```bash
cd src-tauri/crates/openbeats-app
cargo build -q                                   # bin: target/debug/openbeats-gpui
cargo test -q --no-default-features              # all lib tests incl. i18n coverage
cargo fmt && cargo clippy -q --all-targets       # must be clean (openbeats-audio has 27 old warnings)
```

### Translations

Every string passed to `tr` or `trf` must exist in all 13 languages;
`tests/i18n_coverage.rs` enforces this.

1. List the missing strings:

   ```bash
   cargo test -q --no-default-features --test i18n_coverage 2>&1 \
     | sed -n '/untranslated strings:/,/^$/p' | grep '^src' | sed 's/^[^:]*: //' | sort -u > /tmp/missing.txt
   ```

2. Fill what the web app already translates. The script prints what is left.
   Run it from inside the app crate:

   ```bash
   python3 ../../../scripts/gpui/webtr.py . /tmp/missing.txt
   ```

3. Add the remaining strings by hand:

   ```bash
   python3 ../../../scripts/gpui/addtr.py . '{"Key":{"de":"…","es":"…",…all 13…}}'
   ```

### Screenshots

These run headless and need Xvfb, weston, xdotool, ImageMagick and Mesa
lavapipe.

```bash
BIN=$CARGO_TARGET_DIR/debug/openbeats-gpui scripts/gpui/gshot.sh /tmp/shots key,F9,mixer 261,24,viewmenu
```

The window is 1440×900. Useful coordinates:

- View tabs, at y≈70: Playlist 760, Piano roll 880, Mixer 990, Session 1100,
  History 1190, Changelog 1285.
- Menus at y=24: File 182, Edit 220, View 261, Help 304.
- Master meter (opens the analyzer): 1155,24.

Weston runs in kiosk mode, so a detached window covers the whole screen.

There is no audio device in the container, so playback and meters cannot be
seen moving. For the web reference, run `npm run dev` (Vite on :3000) and
screenshot it with Playwright.

## Done in the GPUI app

These match the web look unless a note says otherwise.

- Frame: top bar (with the web's width breakpoints, so the right-hand actions
  stay on screen at 1440 px), browser | rack | tabbed workspace, hint bar and
  status bar.
- Charcoal plus all 11 web themes, the custom theme editor, theme import/export.
- Channel rack: steps, step graph, sample and linked channels, the channel
  inspector, presets, and per-step **chance, ratchets and conditions**
  (`step_logic.rs`; the hash matches the web values, see `tests/step_logic.rs`).
- Piano roll with tools, chord stamps, ghost notes, clipboard, scale highlight
  and **groove** extract/apply (`groove.rs`).
- Playlist: pattern and audio clips, **track folders**, markers, loop and song
  playback, the slicer, clip DSP, spectral editor and stem separation.
- Mixer: strips with live meters, inserts, effect cards, sends, routing,
  sidechain ducking, freeze, MIDI learn, folders, and the **automation editor**
  (`automation.rs`, `ui/automation.rs`: volume and pan lanes, presets,
  linear/hold/smooth segments).
- Session view with **follow actions** and **Capture to Playlist**.
- History with snapshot diffs, Changelog tab, master analyzer with reference.
- Export to WAV/FLAC, stems, audio and MIDI recording, count-in, **MIDI
  capture** (⟲ in the top bar), and **Collect & save** bundles with media
  relink (`bundle.rs`).
- **CPU meter** next to the master meter.
- **Guided tour** (`ui/tour.rs`): 16 steps with spotlight, starts on first
  launch, replays from Help ▸ Tutorial, "? tour" and the browser's TUTORIAL.
- Settings, command palette (Ctrl+K), crash recovery, autosave, detachable
  Mixer and Piano roll windows.
- **CLAP plugin hosting** (plugin library, editor, inserts); exports render
  the inserts too, waiting for the helper because the render runs faster than
  real time (`MixerRuntime::set_offline`).
- MP3/OGG/M4A export with mastering, audio device selection.
- **Strip pan and pan automation** in the engine (`MixerStrip::pan`,
  `pan_lane`, Web Audio stereo-panner law).
- **Projects hub** (Ctrl+Shift+O), workspace layouts, Reset all, Discord,
  Check for updates with the **update strip**, the Linux
  **PipeWire bridge** strip.
- **Import / export song** (MIDI, Ableton Live Set, REAPER) and the **pack
  import report**.
- **Fix My Mix, Hum to Melody, Inspire Me and Learn** (`assist.rs`,
  `ui/assist.rs`; from the command palette, Learn also from Help).
- F1 manual with **Learn** and **Suggestions & Fixes** buttons.

### Known approximations

- Session step-logic chance repeats with the snapshot loop.
- A track stopped by a follow action is captured as ending on the boundary.
- The Help top-bar button opens the Help menu; the web opens the F1 manual.

## Not ported yet

The splash screen was removed from the web app as well; the GPUI window opens
fast enough not to need one.

**Updater (done).** `release.yml` builds the GPUI app on every platform,
gzips the executable as `synthra-gpui-<os>-<arch>.gz` and signs it with the
same CI secret as the Tauri packages (`tauri signer sign`). The `update-feed`
job publishes `latest-gpui.json` to the `updates` release when all four are
there. The app (`src/updater.rs`) checks the signature with the public key
only, swaps its executable (the old one is kept as `*.old` until the next
launch) and restarts. The first GPUI install comes from the release assets;
macOS builds are a bare executable until the app is bundled.

1. **CI:** the `gpui-desktop` job (latest macOS and Windows runners) was added to
   `pr.yml` but has not run yet; CI runs only on pull requests.
2. **Cut over:** remove Tauri, React and the web build in a final PR.

### Not verified here

The container has no audio device, so playback, meters, the CPU meter and the
MIDI paths were never seen running. Everything visual listed above was checked
in `gshot.sh` screenshots.
Hum to MIDI's microphone capture was not run for the same reason, and no
Suggestions report was sent (it posts to the real community inbox). A CLAP
insert in an offline export was verified with Synthra Gain (`tests/clap.rs`,
ignored by default).

## Landing plan

1. Merge `main` into `feat/gpui-port`, regenerate the test fixtures, and keep
   CI green.
2. Merge PRs #61 → #62 → #63 → #64 in order. After each merge, retarget the
   next PR to `main`. Squash-merge each one once its CI is green.
3. Open a PR for `feat/gpui-port` → `main`. Put before/after screenshots
   (made with `gshot.sh`) in its Screenshots section.
4. Do the remaining items above as separate PRs.
