# Moving OpenBeats from Tauri + React to GPUI

OpenBeats is replacing its Tauri shell and React interface with a native Rust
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

> **Current status and next steps: see [GPUI_HANDOFF.md](GPUI_HANDOFF.md).** The table below is older.

Each item is one or more pull requests. Done means the GPUI app matches the
React app for that area, with tests.

| Area | React source | GPUI |
|---|---|---|
| Project model, open/save `.obeats` (lossless) | `src/model/types.ts`, `store.ts` | Done |
| Pattern and song playback snapshots, effect inserts, volume automation | `src/lib/nativeAudio.ts` | Done (audio clips and freeze to come) |
| Top bar: play/stop, song/pattern, tempo and master drag, view tabs, undo/redo, open/save | `TopBar.tsx` | Done (menus, export, record to come) |
| Channel rack: steps, mute, solo, volume, pan, add from presets, remove, clear, patterns (new, clone, delete, length) | `ChannelRack.tsx` | Done (sample channels, channel settings to come) |
| Undo/redo and history snapshots | `store.ts`, `HistoryPanel.tsx` | Undo/redo done; snapshots to come |
| Channel rack: step graph, chance/ratchets, channel settings, presets | `ChannelRack.tsx`, `StepGraph.tsx` | |
| Piano roll and its tools (quantize, arpeggiate, chords, groove, capture) | `PianoRoll.tsx`, `src/model/*` | Editing, selection (box, toggle, group move), copy/paste/duplicate, scale highlight and the Tools menu (quantize, humanize, legato, chop, glue, strum, arpeggiate, flips, velocity ramps, snap to scale) done; chord stamps, ghost notes, groove and capture to come |
| Playlist: tracks, folders, clips, audio clips, markers, song playback | `Playlist.tsx` | Pattern clips, tracks, mute/solo, loop, seek and song playback done; audio clips, folders, markers to come |
| Session view: launcher, follow actions, capture | `SessionView.tsx` | |
| Mixer: strips, sends, effects, sidechain, freeze, CLAP plugins | `Mixer.tsx`, `EffectEditor.tsx` | Faders, pan, mute, solo, routing shown, effect bypass done; effect editing, sends, sidechain, freeze, CLAP to come |
| Browser: samples, packs, import, preview | `Browser.tsx` | |
| Recording: MIDI input, MIDI learn, audio recording, count-in | `src/lib/midi*.ts` | |
| Analyzer, reference track, CPU meter | `Analyzer.tsx` | |
| Export: WAV/MP3, stems, project bundle | `ExportDialog.tsx` | WAV and FLAC of the song or pattern done (native offline render); MP3/OGG/M4A, stems, bundle to come |
| Settings, audio devices, keymap, themes | `SettingsDialog.tsx` | Language and recent projects done |
| Languages (13 locales) | `src/i18n` | Done: web dictionaries exported to `assets/i18n`, GPUI-only strings in `assets/i18n-gpui`, coverage test |
| Tutorial, changelog tab, help | `Tutorial.tsx` | |
| Crash recovery, autosave | `recovery.rs`, `store.ts` | |
| Updater (same signed feed), installers in `release.yml` | `src-tauri/src/updater` | |
| macOS and Windows CI for the GPUI app | `.github/workflows` | |
| Remove Tauri, React and the web build | | |
