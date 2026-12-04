# GPUI port: handoff

This is where the GPUI port stands and what to do next. It is written for
whoever picks the work up next, person or agent. Read it together with
`docs/GPUI_PORT.md`, which explains the plan and how to run the app. The
parity table in that file is out of date; the lists below replace it.

Last updated 2026-12-04, at commit `7cc8c4a` on `feat/gpui-port`.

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

- Work happens on **`feat/gpui-port`**. It holds 33 commits that are not on
  `main`.
- `main` has 7 commits that are not on this branch: #65–#70 and #60. They are
  web features the GPUI app does not have yet (see "Not ported yet").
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

- Frame: top bar, browser | rack | tabbed workspace, hint bar and status bar.
- Charcoal theme plus all 11 web themes, a custom theme editor, and theme
  import/export as JSON.
- Channel rack: steps, step graph, sample channels, linked channels, the
  channel inspector and presets.
- Piano roll, with tools, chord stamps, ghost notes, the clipboard and scale
  highlighting.
- Playlist:
  - pattern and audio clips, tracks, markers, loop and song playback;
  - the slicer, clip DSP (stretch, pitch, amplify, denoise, invert, DC,
    spectral editor) and stem separation;
  - waveforms drawn from a multi-level overview (`media::Overview`).
- Mixer:
  - strips with dB-scaled live meters for every strip;
  - inserts, effect cards, sends, routing, sidechain ducking, freeze and MIDI
    learn;
  - **folders** (`mixer_folders.rs`: header, M/S/freeze, rename, colour,
    collapse, delete).
- Session view, History with snapshot diffing, Changelog (parsed from
  `CHANGELOG.md`), and the master analyzer with the reference track.
- Export to WAV/FLAC, stem export, audio and MIDI recording, and count-in.
- Settings dialog: Appearance, Workflow, Keyboard, Audio and Open source.
  Knob drag modes (vertical or both; Shift for fine steps), autosave every N
  minutes, and recent projects.
- Command palette (Ctrl+K), Settings (F11), crash recovery, and detachable
  Mixer and Piano roll windows.

## Not ported yet

The list runs roughly in priority order.

1. **Features that landed on `main` after this branch forked.** Merge `main`
   into `feat/gpui-port` first; expect conflicts in `CHANGELOG.md` and the
   test fixtures. Then port each feature from its web source:
   - #65 step chance, ratchets and conditions (native timing parity is
     already in `openbeats-audio`; check after merging);
   - #66 playlist track folders and track moves;
   - #67 portable projects: Collect & Save bundles, media reload, relink;
   - #68 retrospective MIDI capture;
   - #69 groove extraction and groove quantize;
   - #70 audio engine load (CPU) meter;
   - #60 Session follow actions and Capture to Playlist.
2. **Mixer automation editor.** Strips already carry `automation` lanes in the
   model and playback applies them. The UI to draw and edit them is missing.
   The web source is `src/audio/automation.ts` and the automation UI in
   `Mixer.tsx`/`Playlist.tsx`.
3. **Help and the tutorial.** The web `Tutorial.tsx` has a 16-step guided
   tour, already translated. The GPUI "? tour" and "TUTORIAL" buttons have
   nothing behind them yet.
4. **Updater.** The GPUI app should use the same signed feed as the Tauri
   updater in `src-tauri/src/updater` and the shared code in
   `openbeats-audio/src/update.rs`. Verify signatures with the *public* key
   only. Never touch the private key.
5. **CLAP plugin hosting** in the GPUI mixer, plus a few remaining dialogs:
   MP3/OGG/M4A export with mastering, and audio device selection.
6. **CI.** Add macOS and Windows build and test jobs for the GPUI app to
   `.github/workflows`, and update `docs/GPUI_PORT.md`.
7. **Cut over.** Once there is parity, remove Tauri, React and the web build.
   This is a separate, final PR.

## Landing plan

1. Merge `main` into `feat/gpui-port`, regenerate the test fixtures, and keep
   CI green.
2. Merge PRs #61 → #62 → #63 → #64 in order. After each merge, retarget the
   next PR to `main`. Squash-merge each one once its CI is green.
3. Open a PR for `feat/gpui-port` → `main`. Put before/after screenshots
   (made with `gshot.sh`) in its Screenshots section.
4. Do the remaining items above as separate PRs.
