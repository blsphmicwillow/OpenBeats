# Moving Synthra from Tauri + React to GPUI

Synthra is replacing its Tauri shell and React interface with a native Rust
interface built on [GPUI](https://www.gpui.rs). The audio engine
(`src-tauri/crates/openbeats-audio`) is already Rust and stays as it is; the
port moves the project model, the editing logic in `src/store.ts` and every
screen into `src-tauri/crates/openbeats-app`.

## How the switch happens

- The GPUI app is built next to the Tauri app, one area per pull request.
  The Tauri app keeps shipping until the GPUI app does everything it does.
- Both apps read and write the same `.obeats` files. The Rust model keeps
  every field it does not understand yet, so a project saved by the GPUI app
  loses nothing (`tests/parity.rs`).
- Both apps send the engine the same playback snapshot. The fixtures in
  `src-tauri/crates/openbeats-app/tests/fixtures` come from the web app; the
  vitest test `src/lib/gpuiParity.test.ts` fails when the web output changes,
  and the Rust test fails when the port has not followed.
- The browser build is dropped once Tauri is removed (GPUI is desktop only).
- Release: once at parity, `release.yml` builds `openbeats-gpui` installers
  and a new updater replaces `tauri-plugin-updater`, keeping the same signed
  feed. The signing key is never handled by automation.

## Keys

Space play/stop · L song/pattern · Up/Down tempo · Ctrl/Cmd+Z undo ·
Ctrl/Cmd+Shift+Z or Ctrl/Cmd+Y redo · Ctrl/Cmd+S save (Shift: save as) ·
Ctrl/Cmd+O open · Ctrl/Cmd+N new · Ctrl/Cmd+R export · F5 playlist · F6 channel rack ·
F7 piano roll · F9 mixer.

Piano roll: Shift+drag box-selects (add Ctrl/Cmd to extend) · Ctrl/Cmd+click
toggles a note · Ctrl/Cmd+A select all · Ctrl/Cmd+D duplicate · Ctrl/Cmd+C/V
copy/paste · Delete removes the selection · Esc clears it.

## Run it

```bash
cd src-tauri/crates/openbeats-app
cargo run                             # the window (needs a GPU or Vulkan driver)
cargo test --no-default-features      # model and playback parity
```

Until Tauri is removed the app is its own Cargo workspace with its own
`Cargo.lock`: gpui pins `core-foundation` exactly, which would otherwise
downgrade the Tauri app's macOS MIDI dependency.

Linux needs `libxkbcommon-x11-dev`, `libwayland-dev`, `libxcb1-dev`,
`libfreetype6-dev`, `libfontconfig1-dev` and `libasound2-dev`.

gpui 0.2 depends on `xattr` 0.2, which no longer compiles against current
`libc` on Linux; `vendor/xattr` is that crate with `ENOATTR` mapped to
`ENODATA`, wired in through `[patch.crates-io]` in the app's `Cargo.toml`.

## Parity checklist

Current status, next steps and known gaps: [GPUI_HANDOFF.md](GPUI_HANDOFF.md).

| Area | React source | GPUI |
|---|---|---|
| Project model, open/save `.obeats` (lossless), bundles, relink | `src/model/types.ts`, `store.ts` | Done |
| Playback snapshots, inserts, volume and pan automation, step logic | `src/lib/nativeAudio.ts` | Done |
| Top bar, menus, breakpoints, CPU meter, MIDI capture | `TopBar.tsx` | Done |
| Channel rack: steps, step graph, chance/ratchets/conditions, settings, presets | `ChannelRack.tsx` | Done |
| Undo/redo and History snapshots with diffs | `store.ts`, `HistoryPanel.tsx` | Done |
| Piano roll: tools, chord stamps, ghosts, groove | `PianoRoll.tsx` | Done |
| Playlist: tracks, folders, clips, audio clips, markers, clip DSP | `Playlist.tsx` | Done |
| Session view: launcher, follow actions, capture | `SessionView.tsx` | Done |
| Mixer: strips, folders, sends, effects, sidechain, freeze, MIDI learn, automation, CLAP plugins | `Mixer.tsx`, `ClapPluginEditor.tsx` | Done |
| Browser: samples, packs, import with report, preview | `BrowserPanel.tsx`, `PackImportReport.tsx` | Done |
| Recording: MIDI input, audio, count-in | `src/lib/midi*.ts` | Done |
| Analyzer and reference track | `Analyzer.tsx` | Done |
| Export: WAV/FLAC/MP3/OGG/M4A with mastering, stems, CLAP inserts | `ExportDialog.tsx` | Done |
| Projects hub, workspace layouts, import/export MIDI, Live Set, REAPER | `ProjectHub.tsx`, `ExchangeDialog.tsx` | Done |
| Fix My Mix, Hum to Melody, Inspire Me, Learn | `FixMyMix.tsx`, `HumToMelody.tsx`, `InspireDialog.tsx`, `LearnDialog.tsx` | Done |
| Settings, themes, keymap, audio devices | `SettingsDialog.tsx` | Done |
| Languages (13 locales) | `src/i18n` | Done |
| Tutorial, changelog tab, help menu, F1 manual, Suggestions & Fixes | `Tutorial.tsx`, `HelpDialog.tsx` | Done |
| Update strip (notify-only) and PipeWire bridge warning | `UpdateBanner.tsx`, `BridgeBanner.tsx` | Done; signed in-place updates blocked (below) |
| Crash recovery, autosave | `recovery.rs`, `store.ts` | Done |
| Updater (same signed feed) | `src-tauri/src/updater` | Blocked until GPUI packages are in the feed |
| macOS and Windows CI | `.github/workflows/pr.yml` | Jobs added (`gpui-desktop`), not yet run |
| Remove Tauri, React and the web build | | Not started |
