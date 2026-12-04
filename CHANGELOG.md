# Changelog

The same entries are bundled into the app and shown in the **Changelog** tab, so the notes ship with the build.
Released versions are mirrored by hand in `src/lib/changelog.ts` (bump `APP_VERSION` in `src/lib/version.ts`). The **Unreleased** section is generated into the app by `npm run changelog:sync`; a test fails if either drifts.

## Unreleased

## 1.1.3 - 2026-12-04

### Synthra desktop app

- A new desktop app built on GPUI ships next to the existing one: the same studio, drawn natively on the GPU instead of in a web view. Every view, dialog and tool is there: channel rack, piano roll, playlist, mixer with effects and routing, Session view, history, analyzer, exports, CLAP plugins, the Projects hub and the helpers (Fix my mix, Hum to melody, Inspire, Learn).
- It updates itself: a newer build is offered in the strip under the top bar, checked against the release signing key before it is installed, and the app restarts into it with your unsaved work offered back.
- Download `synthra-gpui-<platform>.gz` from the release, unpack it and run the program inside.

### Knobs and faders

- Scroll over any knob, fader or value box to raise or lower it; hold Shift for finer steps. The tempo moves one BPM per wheel notch.

### Pan automation and plugins in exports

- Pan lanes now play in the native engine and in exports, not only volume lanes, and each mixer strip's pan applies everywhere.
- CLAP plugin inserts are heard in exported files on Linux: offline renders wait for the plugin instead of skipping it.

### Name and startup

- OpenBeats is now **Synthra** everywhere, including the GitHub repository (`blsphmicwillow/Synthra`; old links redirect) and the installer file names. Projects, settings and installed copies carry over unchanged.
- The splash screen is gone; the studio opens straight away.

### Audio engine load meter

- The desktop app's top bar shows how hard the audio engine is working: the share of each buffer period spent rendering, with the worst block in the tooltip. It turns amber at 60% and red at 90%; above 100% the sound glitches, so raise the buffer size or freeze tracks.

### Groove extraction

- Take the feel of something played by hand: select notes in the Piano roll and choose **Tools → Groove → Extract groove from selected notes**, or right-click a Playlist audio clip → **Extract groove** to take it from the clip's hits. The groove keeps how late or early each 16th lands and how hard it hits, and is saved with the project.
- **Tools → Groove** applies any saved groove, or the built-in **Swing 16**, **Laid back** and **Pushed** shapes, to the selection at 100% or 50%, or to every channel of the pattern at once, as one undo step.
- Nested menu flyouts keep opening to the left once there is no room on the right, instead of covering the menu they came from.

### MIDI capture

- Played something good without recording? The **⟲** button in the top bar (or **Capture the last phrase you played** in the command palette) writes your last phrase into the current pattern on the selected channel, as one undo step. It works for MIDI keyboards and the computer keyboard.
- Synthra remembers the last few minutes of notes you play while not recording; the badge shows how many. A pause with no keys held starts a new phrase, and Capture keeps only the newest one.
- Played with the transport stopped, the phrase starts at the top of the pattern and keeps its timing at the project tempo, growing the pattern up to 8 bars if it needs room. Played while the song runs, notes land where you played them, wrapping around the pattern.

### Portable projects

- **File → Collect & save with media…** writes one `.obeatspack` file holding the project, every audio clip and frozen-strip recording, and the one-shot samples loaded on channels. Open it on another computer (File → Open project…) and everything plays straight away.
- Reopened projects now decode their audio clips at once, so they draw and play without re-importing anything. Before this, only export reloaded them.
- When a project points at audio this computer does not have, a notice says how many files are missing, and **File → Relink missing media…** lets you pick files: they are matched by name, stored, and every clip that used them is updated in one undo step.

### Playlist folders

- Group Playlist tracks into **folders**: right-click a track → **Folder** → **New folder with this track**, then add others the same way. Members sit together under a header row with their own colour stripe.
- Collapse a folder to hide its tracks; the header keeps a mini overview of every member's clips. The folder's **M** and **S** mute or solo all members, and **Ungroup** puts the tracks back as they were. Every change is one undo step.
- Tracks can now move down as well as up. Moving or deleting a track now carries its audio clips and its Session view column along. Before this, only pattern clips followed.

### Step chance, ratchets and conditions

- Right-click a lit step in the Channel rack for **Chance** (100/75/50/25/10%), **Ratchet** (×2 to ×8 retriggers inside the step) and **Condition** (play only on loop 1 of 2, 2 of 4, 8 of 8 …). The step's lit part shows its chance and a corner tag shows a ratchet or condition.
- Chance is seeded, so playback, the desktop engine and every export play the same take. **Re-roll chance steps** in the same menu rolls them all again, as one undo step.
- Right-clicking a step no longer clears the whole channel straight away; **Clear notes in this pattern** is in the step menu instead.

### Engine parity

- The desktop engine now swings odd 16ths exactly as the browser engine and WAV export do. It used to ignore **Swing**.
- Notes between grid lines (1/32, 1/64 and triplet positions from the piano roll) now start on time in both engines. The browser engine skipped them, and the desktop engine rounded them to the nearest 16th.

### Session view

- **Follow actions**: right-click a slot → **Follow action** to make a track move on by itself after 1, 2, 4, 8 or 16 bars: to the next or previous slot (wrapping round), the first, a random one, any other one, the same slot again, or stop. Slots show their action as a small badge, and a launch you queue yourself always wins.
- **Capture to Playlist** records a performance: arm it, launch slots and scenes (follow-action moves count too), and when you stop, every clip you played lands in the Playlist after the existing arrangement, on a bar line, as one undo step.
- Context-menu submenus open again. Rows with a ▸ (the Piano roll's Quantize, Arpeggiate and Velocity ramp, and the new Follow action) never showed their items; they now open on hover or click, and → / ← / Escape move in and out of them from the keyboard.

## 1.1.2 - 2026-12-03

### Fixed

- The top bar fits the window again. Between 1024 and 1919 px wide it ran wider than the screen, so Bounce, Plugins, Settings and Help scrolled out of reach (at 1440 px the bar needed about 1710 px). It now sheds the GPL chip, the logo wordmark, the Bounce and Plugins labels (their icons stay), the time signature and undo/redo, in that order, as the window narrows.
- Stem export keeps sidechain ducking. Each stem used to derive its ducks from its own muted copy of the song, where the key strip is silent, so a ducked stem lost the pump and no longer summed to the mix. The schedule now comes from the whole song, and a frozen key strip leaves stems un-ducked exactly as it leaves the mix. Soloing a channel no longer removes the pump either, since stems ignore solos.
- Song export now honours each mixer strip's fader, pan, mute and solo. Before this, the offline render (browser WAV export, and desktop export of projects without CLAP inserts) started every strip at unity, centred and unmuted. Only automated faders and pans were applied.

### Languages

- Four new interface languages: **Português (Portugal)**, **Русский**, **Türkçe** and **한국어**, for fourteen in all. Every string in the app, including the new tour, is translated, and the coverage test now guards all thirteen translations.

### Tutorial

- The guided tour is rewritten for today's Synthra: 16 steps now cover recording and count-in, the step graph, piano roll tools and chord stamps, audio-clip slicing and stem separation, the Session view, sidechain ducking and folders, MIDI keyboards and MIDI learn, the master analyzer and reference track, stem export and automatic updates.
- The tour is translated into every interface language, highlights the Record button, Session view, master meter and Settings button it talks about, and renders keys as keycaps.

### Changelog tab

- The Changelog tab now opens with **In this build**: everything that arrived through automatic updates since the last numbered release, generated from the same notes as `CHANGELOG.md` so the two cannot drift.

### Recording count-in

- **Recording count-in** in Settings → Audio → MIDI adds one or two bars of clicks before a take: arm Record (or the 🎙 button), press Play, and the countdown runs beside the Play button before the take starts.
- Play or Stop during the count-in cancels it, including clicks that have not sounded yet, so a false start costs nothing. Session launches and playback that is already rolling never count in.

### Piano roll

- Select many notes: Shift+drag a box, Shift+click to add or remove, Ctrl+A for all. Drag or resize the whole selection at once.
- Copy, cut, paste and duplicate notes (Ctrl+C / X / V / D), delete with Delete, nudge with ←/→ and transpose with ↑/↓ (Shift for an octave).
- A **Tools** menu works on the selection (or every note): quantize at 100% or 50%, humanize, legato, chop, glue, strum, arpeggiate (up, down, up and down), flip in time or pitch, velocity ramps and snap to scale. Each is one undo step.
- **Ghosts** shows the other channels' notes in the pattern behind the one you edit.

### Chord stamps

- A **stamp** menu in the piano roll toolbar turns each click into a whole chord: major, minor, diminished, augmented, sus2, sus4, major 7, minor 7, dominant 7, add 9, minor 9, power and octave.
- **Triad in key** and **Seventh in key** stack thirds from the selected key and scale, so clicking each degree gives its diatonic chord (C, Dm, Em… in C major). A click off the scale snaps down onto it. A stamped chord is one undo step.

### Sidechain ducking

- Any mixer insert can **duck from** another one (in the strip inspector, next to sends), the classic kick-pumps-the-bass sound. A **Duck** knob sets the depth (up to -20 dB), and a ⇣ marks ducked strips.
- The desktop engine follows the key strip's level sample by sample (3 ms attack, 120 ms release, -30 dB threshold). Its sidechain ducker was already in the Rust mixer but never connected; it now runs during playback. Web Audio has no sidechain input, so it dips on every note the key strip's channels play, live and in exports and stems.

### Reference track

- The master analyzer has a **Reference** row. **Load reference…** takes a finished song (WAV, MP3, OGG, FLAC), measures its integrated loudness, and renders your mix offline to measure it too.
- **A · Mix / B · Reference** flips between them while the transport plays: B silences the mix and plays the reference from the song position, and A brings the mix back. **Match loudness** turns the reference up or down to your mix (shown in dB, up to ±24 dB), so you compare the balance instead of the volume. **Re-measure mix** updates the match after you change the mix.
- The reference is not saved with the project. It plays through the system's default output, which can differ from the native engine's device, and the analyzer keeps measuring the mix, so it reads silence while B is on.

### Step graph

- **Graph** in the channel rack header opens a velocity lane under the selected channel's steps. Drag across it to draw velocities. A fast sweep fills every step it passes, Alt+click resets a step to 85%, and ↑/↓ nudge a focused bar.
- Each bar sets every note that starts on that step, so chords move together. Empty steps have no bar, and a whole drag is one undo step.

### MIDI learn

- Right-click a mixer fader or pan knob, or the channel Vol, Pan or Tone knob, and choose **Link to MIDI controller**. The control pulses until you move a knob or fader on your hardware, and that CC (on that MIDI channel) drives it from then on.
- Linked controls show a small dot and their CC in the tooltip. **Remove MIDI link** in the same menu unlinks one. Links are saved with the project, and a sweep of controller moves is one undo step.
- The links change the project like the on-screen controls. During desktop (native) playback only the master fader is applied live, as with the mouse; the rest applies on the next Play.

### Stem export

- **Export stems** in the Export audio dialog renders one 32-bit float WAV per mixer insert that has channels on it, plus one for the Playlist's audio clips, and saves them as a single `.zip`.
- Each stem is the full song with every other channel muted, solos ignored and the master inserts bypassed, so the stems line up from bar 1 and sum back to the pre-master mix. Frozen inserts use their freeze. Every stem is padded to the same length.

### Session view

- A new **Session** tab is a clip launcher. Columns are Playlist tracks and rows are scenes. Put a pattern in any slot from its menu, then click to launch it.
- Launches wait for the next bar, beat or 1/16 (your choice). Each track plays one slot at a time, looped from where it started. **▶ scene** launches a whole row, ■ stops one track, and **Stop all clips** stops them all on the boundary.
- The slot grid is saved with the project. Session playback runs on the Web Audio scheduler, also in the desktop app, because launches change what plays while it runs.

### Slicer

- **Slice…** on any Playlist audio clip cuts it into separate clips at its transients (with a sensitivity control) or every 1/16 to 1 bar. The waveform preview shows each cut before you commit.
- **Snap slices to** a 1/16, 1/8 or 1/4 grid moves each slice onto the beat without stretching it, which tightens a loose drum loop. Slicing is one undo step, and the slices play on both engines like any other clip.

### Master analyzer

- A floating **Master analyzer** (click the master meter, or **View → Master analyzer**) stays open while you work. It shows a log-frequency spectrum with peak hold and a stereo field (goniometer).
- Loudness to ITU-R BS.1770 / EBU R128: momentary, short-term and gated integrated LUFS, plus how far the integrated value sits from your export mastering target. It also shows sample peaks per side and phase correlation.
- It works on both engines: the desktop reads the native engine's rendered master, and the browser taps the Web Audio master bus.

### Audio recording

- Record audio straight onto the Playlist: arm **Record** and the 🎙 button next to it, then roll. When you stop, the take becomes an audio clip where recording began, on the first track that is free over its length (a new track if none is). Undo removes it.
- The desktop app records through the native input stream (choose the device in **Settings → Audio**); the web build uses the browser microphone with echo cancellation, noise suppression and auto-gain off, so instruments and vocals stay untouched.

### MIDI keyboard

- Play the selected channel from any MIDI keyboard, at the played velocity, held until you let go. The sustain pedal works too. The desktop app reads MIDI natively on Windows, macOS and Linux; the web build uses Web MIDI.
- With Record armed and the transport running, played notes are written to the current pattern with their real length and velocity, snapped to the grid if you like. Each take is one undo step.
- **Settings → Audio → MIDI keyboard** turns input on or off, picks a device (or all of them) and sets snapping.

### Mixer

- Mixer folders: group strips under collapsible headers, then rename, recolour, mute, solo or freeze the whole folder in one action. Collapsed folders are saved with layouts.
- Strip freeze: freeze a channel-fed strip in Song mode so its channels and inserts render once and play as audio, while the fader, pan, mute, solo, sends, routing and automation stay live. An out-of-date freeze keeps playing with a badge until you refreeze it.
- Convert a frozen strip to a Playlist audio clip, or unfreeze it to return to live instruments. Missing frozen media falls back to live for that playback pass.

### Updates

- Synthra updates itself: on launch it downloads the newest build in the background, checks its signature, installs it and reopens, on Windows, macOS (Apple silicon and Intel) and Linux. It never restarts while you are working; a **Restart now** banner appears instead and the update installs when you quit.
- Fixes reach you without a version bump: every build has a build number, shown in Settings → Updates.
- Turn it off in Settings → Updates → **Install updates automatically**.
- If an update ever fails to start twice, automatic updates pause and the app tells you.
- Settings → Updates shows when the last check ran and offers a **Report a problem** link that opens the GitHub issue form with your version and build filled in.
- A failed install keeps the update offer and its message, instead of hiding both.
- Quitting right after an update is no longer counted as a failed start, so a healthy build does not pause automatic updates.
- The update feed takes its version from `src-tauri/tauri.conf.json` and keeps the two previous builds' packages, so a download already in progress can finish.

### Community

- **Discord support** in the Help menu, Settings → Open source, the README and the GitHub New issue page.

## 1.1.1 - 2026-12-02

**Synthra v1.1.1 - Audio-clip editing: stretch, pitch, noise reduction, a spectral editor and stem separation, plus six new languages and Intel Mac builds.**

### Audio clips

- Process audio on any Playlist audio clip: time stretch (pitch preserved), pitch shift (length preserved), noise reduction, amplify, invert polarity and remove DC offset.
- Spectral editor: see a clip as a spectrogram, drag a box over a sound and turn just that region down (or up).
- Separate stems: split a clip into drums, bass, vocals and other on four new tracks, on your device, with no model download.
- Every edit runs off the UI thread, renders new audio that the browser and desktop engines play identically, and one Undo restores the original.

### History

- Compare any snapshot with the current project and see what changed: tempo, channels, notes, clips, markers and mixer.

### Languages

- Six new interface languages: Italiano, Português (Brasil), Nederlands, Polski, 日本語 and 简体中文, alongside English, Español, Français and Deutsch.
- The language picker is easier to find: View → Language…, a command-palette entry, and the English word “Language” beside the translated label.
- The hint bar, update banner, theme colour editor, Inspire Me and History are now translated.

### Platforms

- Intel Macs get their own DMG, next to Apple silicon, Windows and Linux.
- Every pull request now builds and tests Linux, Windows, macOS (Apple silicon) and macOS (Intel).

### Fixes and maintenance

- RUST_LOG=debug now prints the audio-flow diagnostic line it promised (device, rate, buffer, callbacks, peak) every 5 seconds.
- The README no longer says Linux CLAP plugins are unrouted; only Windows and macOS inserts are.
- Build toolchain moved to Vite 8 and Vitest 5; npm audit reports no vulnerabilities.
- Discord Rich Presence updated to 1.1.

### Credits

- Lizard (lizardman124) is credited as one of Synthra’ main developers.

## 1.1.0 - 2026-11-15

**Synthra v1.1.0 - Linux CLAP plugins now reach the mixer.** Effects load into a supervised helper and are applied by the native engine, in live playback and in the offline export.

### Plugin hosting

- Linux CLAP effects are routed per strip into the native mixer, so loading one changes what you hear.
- Hosting is supervised: the helper runs out of process and the audio callback only exchanges fixed-size blocks through a real-time safe bridge.
- A plugin that fails to load, stalls or exits is reported and isolated, and the rest of the project keeps playing.
- Plugin latency is measured and compensated; parameter changes and state are saved with the project and restored on load.
- A native editor-window path opens plugin UIs without blocking audio.
- New coverage: `clap_smoke` and the helper protocol tests exercise loading, block processing, latency reporting and failure handling.

### Fixes

- Windows: the X11 window handle conversion used the wrong integer width, which broke the desktop build.
- CI: the Linux audio capture check is more reliable, and all five checks pass (Web, Audio Linux, Audio Windows, Desktop Linux, Desktop Windows).

### Status

- The release gate for 1.1.0 is automated: five CI checks on the merged commit. No hardware report is attached to this version yet.

### Not in this release

- Windows and macOS plugin inserts are still not routed into the audio callback.
- Playlist audio clips, per-clip effects and pan automation remain Web Audio only.

## 1.0.9 — 2026-11-12

**Synthra v1.0.9 — audio reliability. The app now tells you why it is silent, and the Linux packages install the bridge that makes it audible.**

Native installers for Linux, Windows and macOS are built by CI from the `v1.0.9` tag and attached to that GitHub release.

**What is confirmed on hardware:** the Linux stall/reopen loop is fixed on one
machine — Arch, PipeWire, Bluetooth A2DP — where the previous candidate produced
16 "callbacks stalled" lines, 17 stream opens and eight PipeWire nodes in 30
seconds; the same route now runs one stream with no reopens. **What is not yet
verified on hardware:** Windows, macOS, PulseAudio-only Linux, and the
experimental `openbeats-linux-nolibva` AppImage. Nothing here claims that sound
works on any platform beyond that single machine.

### Linux audio

- Debian and RPM packages now depend on the ALSA sound-server bridge (`pipewire-alsa`, or `libasound2-plugins` on Debian). Without it CPAL opens a null or busy ALSA device and the app stays silent with no error. The Arch package notes the same requirement instead of forcing it.
- The ALSA device picker hides the generic `default`/`pulse` entries only when a `pulse` or `pipewire` PCM is actually present, so a missing bridge no longer hides the only outputs that work.
- Raw ALSA names are labelled “ALSA default” and “ALSA system default” instead of the CPAL backend string.
- A rejected fixed buffer (low-latency mode) retries at the device default instead of failing the stream.
- Sample previews resolve the saved sink the same way project playback does, so a reconnected Bluetooth headset no longer strands them.
- A stream that stops calling back no longer reopens forever with the buffer that just failed. The watchdog escalates 256 → 512 → 1024 frames, allows three reopens in 30 seconds, and then stops with a persistent error that names the attempts and the buffers instead of looping. Bluetooth and PipeWire sinks that cannot sustain a tiny quantum end in that error, not in a stream that rebuilds itself every two seconds.
- Each reopen writes one line with its reason, the milliseconds since the last callback and both buffer sizes, and the count appears in Stream health and Copy diagnostics.

### Diagnostics

- Settings → Audio has a Stream health row: callbacks, peak, rebuild count, stream errors and the last error.
- The Test tone ends in a verdict — healthy, stalled (opened but never ran) or silent (ran but produced no signal) — with advice that differs per platform: the ALSA bridge on Linux, exclusive mode and the Volume Mixer (including `msedgewebview2.exe`) on Windows, System Settings and aggregate devices on macOS.
- Native audio failures raise a toast with the engine's own message instead of a console warning, and repeated identical failures collapse into one.
- A one-time Linux notice appears when a sound server is running but ALSA has no bridge device, so the fix is visible before anyone files a bug.
- **Copy diagnostics** puts the version, host, device, sink, buffer, callback, deadline and stall-reopen numbers on the clipboard in one block, and `scripts/linux-audio-probe.sh` prints the same facts from a terminal.
- The desktop build no longer creates a Web Audio output beside the native stream: WebKitGTK backs that context with its own GStreamer sink, which is where the second `openbeats` sink-input came from. Web Audio is now created on demand, by the features that only exist there.

### Browser preview

- The browser build auditions loaded samples through Web Audio; previously clicking one did nothing.

### Build and CI

- Pull requests now typecheck and build the web app and compile the native and desktop crates on Ubuntu 22.04 and Windows.
- A new headless audio smoke test renders a fixed project offline and fails below an RMS threshold; a Linux step opens the ALSA `null` device and fails if the stream never calls back.

### Not in this release

- Plugin hosting is unchanged. The plugin browser, downloads and the Synthra Gain plugin ship, but hosting on Linux is still unavailable and inserts are not routed into the native callback, so plugins are not described as working in the mixer.
- Playlist audio clips, automation and the modular effect graph remain Web Audio only.

## 1.0.8 — 2026-11-11

**Synthra v1.0.8 — audio settings that survive restarts, and Linux devices you can identify.**

Native installers for Linux, Windows and macOS are built by CI from the `v1.0.8` tag and attached to that GitHub release.

### Audio settings

- Output and input device choices, low-latency mode, cue level and input monitor level are saved with your settings and restored on launch.
- The saved output and latency are applied before the startup chime and before the first playback; if the device has disappeared, playback falls back to the system default.
- The playback hint shows the chosen device's friendly label instead of the raw CPAL backend name.

### Linux audio devices

- PipeWire/PulseAudio sinks are listed with their real descriptions, including Bluetooth/BlueZ, HDMI/DisplayPort (`screen`) and USB outputs.
- ALSA card names are read from `/proc/asound/cards`; generic `default`/`pulse`/`pipewire` entries no longer hide the actual endpoint.
- Selecting a PipeWire/Pulse sink routes the stream to that sink using `PULSE_SINK`/`PIPEWIRE_NODE`, with the previous environment restored after opening.
- Output devices whose default format is an unsupported I24/U24 configuration now fall back to a supported format; I8/U8 output is also accepted.

### Audio recovery

- The selected output is retained when a stream fails; the engine no longer replaces a Bluetooth headset with a fallback device permanently.
- On Linux, a recreated BlueZ sink is matched by its Bluetooth address, so a profile change from `bluez_sink…a2dp_sink` to `bluez_output…1` keeps the same headphones selected.
- PipeWire/PulseAudio route changes, stalled callback streams and changed default sinks now trigger a bounded reopen.
- Windows, macOS and raw ALSA outputs watch the selected physical device and return to it when it reconnects.
- Native playback resumes at the last rendered step after a rebuild instead of dropping the transport, and the cue level is preserved.

### Verification

- Added settings migration, immediate-persistence, BlueZ alias and cross-platform device-return tests.

## 1.0.7 — 2026-11-11

**Synthra v1.0.7 — native mixer inserts and routing, plus Linux master-volume control.**

Native installers for Linux, Windows and macOS are built by CI from the `v1.0.7` tag and attached to that GitHub release.

### Native mixer

- All fourteen insert types now run in the Rust/CPAL callback: 3-band and 10-band EQ, compressor, limiter, reverb, delay, drive, filter, chorus, phaser, bitcrusher, tremolo, auto pan and ring modulator.
- The insert rack has **Chain** and **Effects** tabs; browse every effect by category and add it to the selected strip.
- Per-strip routes, sends, mute/solo and volume automation execute in the native callback.

### Linux master volume

- The master volume knob now sends live gain changes to the native CPAL engine instead of only changing the saved project.
- Starting playback adopts the project master gain, so the saved volume is audible immediately.

### Playlist

- Fade handles remain available on selected pattern and audio clips; drag either handle or use the context-menu crossfade.
- Playlist audio clips, per-clip effects and pan automation remain Web Audio only; native CPAL audio-clip playback is pending.

## 1.0.6 — 2026-11-11

**Synthra v1.0.6 — arrangement markers, section loops and RPP marker interchange.**

### Playlist markers

- Add named markers at the playhead from the playlist toolbar or with **F6**.
- Click a marker to jump to it, drag it to move it, double-click to rename it, or right-click to loop from it to the next marker.
- **Alt+Left** and **Alt+Right** move between markers without changing the loop.
- Markers are persisted in `.obeats` projects and old projects load with an empty marker list.
- Pattern and audio clips have visible fade handles. Selecting a clip exposes gain, pan and fade controls in the inspector.
- Right-clicking an overlapping clip offers a one-click crossfade with the next clip.
- Browser samples can be dragged onto playlist lanes, and playlist drags no longer select surrounding interface text.
- Offline export now includes playlist audio clips and reloads their media for saved projects before rendering.
- Mixer **volume and pan automation lanes** with **linear, hold and smooth** segments. Click to add points, drag to edit, select a point and choose its outgoing segment shape, right-click to remove, and clear a lane from the mixer.
- **Tempo-synced presets**: a four-bar smooth fade-in, a 1/8-note tremolo and a 1/4-note ducking pulse. Presets replace the selected lane and stay aligned to the 16th grid as the project tempo changes.
- Automation is **Web Audio only**. Projects with automation points use the Web Audio transport for playback, and the same ramps are applied during offline bounce; native CPAL playback ignores automation.
- The tutorial welcome title and the native splash document now read the package version, so they cannot drift from the release.
- Split the selected pattern or audio clip at the playhead from the playlist toolbar or clip menu; the split preserves outer fades and media.
- Reverse and peak-normalize selected audio clips from the inspector or clip menu. ENGINE: **Web Audio only**, applied identically during live playback and offline bounce; native CPAL audio-clip playback remains pending.
- Audio clips keep a persisted source offset, so splitting a clip makes the right-hand half resume at the cut point instead of replaying the file from the beginning; the waveform follows the same segment.
- Slip-edit audio clips by Alt-dragging the clip or using the inspector's Slip field, moving the source window without moving the timeline clip. ENGINE: **Web Audio only**.
- Copy, cut and paste pattern or audio clips at the playhead with Ctrl/Cmd+C/X/V, and nudge selected clips with Shift+Arrow keys. Pasted audio clips keep their source offset, fades, reverse and normalize flags.
- Select several clips with Shift/Cmd-click. The batch inspector edits gain and fades across the selection and quantises every start to the snap grid as one undo step; Shift+Arrow nudges the whole selection.
- **Linked channel creation**: the Channel Rack's Linked menu creates an instrument channel, a playlist track and a mixer strip together, with a shared name and colour and automatic routing to the master.
- **Relink existing channels**: relink any channel from its rack menu to move it onto a fresh playlist track and mixer strip, carrying its inserts, sends, gain, pan and group. The previous strip is retired only when no other channel feeds it, and routes or sends that pointed at it follow the channel.
- **Saved FX-chain templates**: save a strip's insert chain from the mixer's **Chains** menu and recall it on any other strip, including the master. Templates store the complete chain and are kept with your settings on the device.
- **Named workspace layouts**: save panel widths, browser visibility, the active view and collapsed mixer groups in **Settings → Appearance**, then restore the whole workspace with one click. Saved layouts also appear in the **View** menu for recall without opening Settings, with a tick on the layout currently in effect; changing a panel size, the browser, the active view or a strip's collapse state clears it.
- Added ten original instruments covering synthesis families the rack lacked: **Anvil** (modelled drum), **Prism** (additive), **Sundial** (analog poly), **Cordwood** (physical string), **Vector Nine** (FM hybrid), **Acid Well** (resonant mono bass), **Dice** (channel-seeded generative), **Dust Devil** (granular), **Chatter** (formant voice) and **Hammer Felt** (felted piano). ENGINE: **both** — each preset now has a native Rust/CPAL voice and a Web Audio voice. The two engines share the design and parameters but are not sample-identical.
- Added [a one-by-one purpose map](docs/FL_INSTRUMENTS_EQUIVALENTS_2026.md) for the 39 instruments listed on FL Studio's editions page. Synthra counterparts are original engines with original names; no names, artwork, presets or DSP are copied.
- Added original **Glass Keys**, an inharmonic bell instrument implemented in both the Rust/CPAL voice pool and Web Audio.
- Added original **Velvet Choir** (additive formant pad) and **FM Bass** (two-operator sine bass), both implemented in the Rust/CPAL voice pool and Web Audio.
- Added original chorus, phaser and bitcrusher inserts. They are Web Audio effects and render into the offline bounce alongside the existing inserts.
- Added Web Audio **Tremolo**, **Auto Pan** and **Ring Mod** inserts, also rendered into offline bounces.
- Added **Help ▸ Learn**, a lazy-loaded walkthrough of every module plus a complete first-song path. Progress is stored on the device; Learn makes no network calls and creates no account.
- The visual playhead now paints at display refresh rate from the transport clock, while pointer drags commit at a throttled rate and Web Audio seeks no longer stop and restart playback.
- Fixed offline export using pattern-local note steps instead of absolute song steps; later arrangement clips no longer collapse toward the start of the bounce.
- REAPER `.rpp` export writes the marker list and import reads it back.

Markers are arrangement data only and do not change which engine plays audio. Pattern clips keep the Rust/Web Audio split; playlist audio clips remain **Web Audio only** with native playback pending.

## 1.0.5 — 2026-11-11

**Synthra v1.0.5 — playlist audio clips, honest engine documentation and an automated theme audit.**

Linux, Windows and macOS installers are built by CI from the `v1.0.5` tag and attached to that GitHub release.
1.0.4 stays available from its own tag.

### Playlist audio clips (Web Audio only)

- Drop a WAV, MP3, OGG, FLAC or AIFF file on a playlist lane to create an audio clip with a waveform, gain, pan,
  fade and loop controls. Clips follow the loop region: a wrap resumes at the wrapped offset instead of going silent.
- Waveforms are built as a peak pyramid in a Web Worker with progressive level-of-detail, so a five-minute 48 kHz
  stereo file does not block the UI thread. The pyramid builds in about 53 ms (measured).
- Media bytes are SHA-256 addressed in the WebView's IndexedDB, so a reopened project can verify its media.
  **Native app-data persistence is planned for 1.1**; 1.0.5 caches media in the WebView.
- **This feature runs in Web Audio only.** The Rust/CPAL engine has no audio-clip voice, so the playlist toolbar
  reads “Playlist audio clips: Web Audio (desktop native pending).”

### Documentation corrections

- The engine split is now stated where users look: CPAL runs the transport, the 16 voices and the master
  EQ → compressor → limiter; reverb, delay, drive, filter and the 10-band EQ are Web Audio only; mixer routing,
  automation lanes and the modular effect graph are tested in Rust but not wired into the CPAL callback.
- Desktop playback and offline bounce can diverge, and per-clip pan is applied per note by Rust while the Web Audio
  fallback uses channel pan.
- Plugin copy matches reality: hosting exists on Windows/macOS through an out-of-process helper, but inserts are not
  routed into the audio callback and Linux hosting is unsupported, so loading plugins into the mixer is still not
  implemented.

### Quality

- New `scripts/qa-visual.mjs` measures WCAG contrast for all 11 built-in themes in both interface modes
  (22 combinations) and writes `docs/QA_THEMES_1.0.5.md` with screenshots.
- **22/22 combinations pass WCAG AA** (4.5:1 body text, 3:1 large/UI). Mint Studio and Studio 2006 needed a small
  `--dim` adjustment to clear the bar.
- Vitest covers playlist audio clips and pack import, and a root Cargo workspace makes `cargo test -p openbeats`
  work from the repository root.

### Verification

- `npm test`, `npm run typecheck` and `cargo test` pass locally, and 22/22 theme combinations pass the contrast
  harness.

## 1.0.4 — 2026-11-10

**Synthra v1.0.4 — working microphone capture on Windows and macOS.**

Linux, Windows and macOS installers are built by CI from the `v1.0.4` tag and attached to that GitHub release.
1.0.3 stays available from its own tag.

### Fixes

- Fixed Windows audio input detection. Input now enumerates all CPAL hosts, prefers WASAPI, and falls back to an
  ASIO host when the installed build provides one.
- The input stream now uses the device's native sample format (F32, I16 or U16) and channel count instead of assuming
  the default format and channels.
- Failed Windows input streams report **“Microphone access denied. Please check Windows Privacy Settings.”** so the
  privacy setting is discoverable instead of producing a generic device error.
- Fixed macOS microphone permission prompts by adding `NSMicrophoneUsageDescription` to `src-tauri/Info.plist` and
  selecting the CoreAudio host explicitly.
- macOS `BuildStreamError::DeviceNotAvailable` now points to **System Settings → Privacy & Security → Microphone**.
- Device enumeration is unified into `AudioDevices { inputs, outputs }`. Only devices that report a usable input or
  output configuration are listed, so ghost endpoints no longer appear in the pickers.
- Input capture uses a dedicated 256-sample buffer, routes monitored input to the master output, and writes recorded
  takes as 16-bit PCM WAV through the `hound` crate.

### Notes

- **Volim cried watching the programming.** We felt that. The audio input bugs were rough. We fixed them.

### Verification

- `cargo check` and `cargo test` cover the audio crate and desktop crate. Windows and macOS installers are built and
  attached by the release workflow.

## 1.0.3 — 2026-11-10

**Crash-free pack importing, FL-style pack layouts and a transparent import report.**

Linux, Windows and macOS installers are built by CI from the `v1.0.3` tag and attached to that GitHub release.
1.0.2 stays available from its own tag.

### Pack importing

- **Import Pack no longer crashes.** The blocking folder/zip picker and the whole import now run on a worker thread
  instead of the UI thread; cancellation returns quietly, real errors reach the UI, and the release profile unwinds so
  an unexpected importer panic becomes an error instead of terminating the app.
- Synthra recognises its own `manifest.json` packs, FL-style category folders (`Kicks/`, `Snares/`, `Hats/`, …),
  generic one-shot zips and flat sample dumps. Samples are categorised from folders or auto-tagged from their names.
- The import report lists imported samples by category, preset metadata, skipped files and reasons, warnings, archive
  sizes and a per-file log.
- ZIP imports are validated before extraction: 500 MB archive and 50 MB sample caps, a configurable 2 GB total budget,
  a 10,000-entry limit, 100× compression-ratio guards, traversal/absolute/backslash rejection, duplicate and symlink
  rejection, and an extension allow-list. Extraction happens in a private staging folder before the pack is indexed.
- Corrupt WAV/AIFF/FLAC/OGG/MP3 headers, oversized files and non-UTF-8 filenames are handled without panicking.
- Pack samples appear in the Browser's Samples tab and can be previewed or loaded; imported zips can be uninstalled
  using a recorded file manifest, while source folders chosen in place are never deleted.
- Packs can be imported from **File → Import pack folder… / Import pack .zip…**, the Browser, or by dropping a zip.

### Updates

- The in-app updater now chooses the installer that matches the running package instead of always downloading the
  AppImage. AppImages are replaced in place and relaunched; deb/rpm updates open the system package installer; Windows
  uses a detached helper so the running executable is not locked while MSI/NSIS installs; macOS opens the DMG without
  closing the app first. Installer URLs are still restricted to this repository's GitHub releases, downloads are
  bounded and AppImage headers are validated before replacement.
- Update failures now show the real error in the banner instead of silently closing the app.
- The AppImage desktop entry now includes `X-AppImage-Version`, so desktop integration and update tools can read the
  installed version.

### Linux AppImage compatibility

- The rebuilt 1.0.3 AppImage carries `X-AppImage-Version=1.0.3`, has an executable payload and bundles no `libfuse`.
  It installs and lists correctly with both Shelly 3.0.6 and Shelly 3.2.1, and its main window opens at 1440×900 in a
  fresh Linux display.
- Linux release builds now request `appimage,deb,rpm` explicitly instead of relying on Tauri's `all` target.
- AppImage builds set `NO_STRIP=1` so linuxdeploy cannot run an outdated strip binary over modern ELF payloads. This
  prevents the malformed-binary/`InvalidExe` failure mode in package managers such as Shelly.
- On Arch, install FUSE 3 with `sudo pacman -S fuse3`. If FUSE is unavailable, or an older package frontend rejects
  the file, run `./OpenBeats_1.0.3_amd64.AppImage --appimage-extract-and-run`.

### FL Studio metadata

- `.fxp` files expose their plugin 4CC, preset name and parameter count as metadata. FXP does not store parameter
  names and Synthra does not host VST2.
- `.fst` files are labelled **FL native — preview only, not executable here** with their readable strings in the notes.
- `.flp` files are offered as a read-only pattern reference with inferred channel/pattern names; they are not played
  or converted. Use FL's MIDI export for a musical transfer.

### Verification

- Adversarial Rust tests cover empty/truncated zips, traversal, symlinks, compression bombs, entry limits, corrupt
  WAVs, oversized samples, non-UTF-8 names and FL preset parsing. A Node test covers the rejected-import UI path.
- See [docs/IMPORT_PACKS.md](docs/IMPORT_PACKS.md) for the supported layouts, manifest schema and limits.

## 1.0.2 — 2026-11-10

**Auditioning through the engine, a draggable playhead, bundled MP3 export and a working updater.**

Linux, Windows and macOS installers are built by CI from the `v1.0.2` tag and attached to that GitHub release.
1.0.1 stays available from its own tag.

### Auditioning and playback

- Browser samples, the channel-rack test note and the metronome now play through a dedicated CPAL preview voice that
  bypasses the sequencer, so they are audible while the transport is stopped. The commands send real buffers to the
  output stream instead of only updating state.
- Clicking an instrument fires a one-shot C4 note at velocity 100 through the native synth; a second click replaces
  the previous preview.
- The metronome is rendered in the audio callback from the playback snapshot, accented every 16 steps, and toggling it
  refreshes the running engine.
- Seeking during native playback now sends a seek command instead of stopping and restarting the stream.

### Timeline and devices

- The playhead is thicker, shows a grab cursor and can be dragged; each drag updates the native playhead position in
  real time. The playlist and piano roll scroll to follow playback when it leaves the viewport.
- Input and output devices show friendly names by default. Dev Mode is off by default and reveals the raw ALSA/
  PipeWire strings, host API, channel counts and sample rates when enabled.

### Export and files

- MP3 export uses the bundled `mp3lame-encoder` (LAME) instead of ffmpeg, at 128/192/320 kbps depending on the
  quality setting. WAV, 24-bit WAV and FLAC remain native; OGG and M4A use ffmpeg when it is installed.
- The desktop export command opens the native save dialog, and **Save project as…** saves `.obeats` files anywhere on
  disk through the same dialog.

### Updates

- The update button downloads the installer for the current platform, accepts only GitHub release URLs from this
  repository, marks the Linux AppImage executable, launches it and restarts the app.

### Performance and tests

- The sequencer renders into a preallocated trigger buffer that the audio callback reuses, removing per-tick
  allocation from the playback path.
- 243 audio-crate unit tests cover the metronome defaults, preview and seek commands, trigger-buffer reuse, installer
  URL validation, the bundled MP3 stream, WAV/FLAC headers, decoding and the DSP modules. CI runs them with the
  `mp3` feature enabled.

## 1.0.1 — 2026-11-10

**Exporters, sample packs, input tools, a rebuilt tour and smoother timeline editing.**

Linux, Windows and macOS installers are built by CI from the `v1.0.1` tag and attached to that GitHub release.
1.0.0 stays available from its own tag.

### Export engine

- Native WAV (16/24-bit) writing and a pure-Rust FLAC encoder (`flacenc`), with MP3/OGG/M4A transcoding through
  `ffmpeg` when it is installed. Encoding runs on a blocking thread behind the desktop export command, which opens a
  native save dialog. The Bounce button keeps rendering WAV directly.
- Sample preview runs on its own stream, so auditioning never interrupts project playback and a second click replaces
  the first preview.

### Packs, samples and preview

- Pack import from a folder or a `.zip`, recursive scanning, name/folder auto-tagging (kick, snare, hat, 808, bass, …)
  and a JSON pack index that the Browser reloads on every launch.
- Symphonia decoding for wav/mp3/ogg/flac/m4a previews on every platform.

### Input, monitoring and tuning

- A CPAL input stream with an optional monitor path, a mono take recorder that writes 16-bit WAV, and a
  normalised-autocorrelation tuner with note and cents display.
- **Dev Mode** in Settings ▸ Audio shows raw device strings, host APIs, channel counts and sample rates.

### Startup, updates and feedback

- A native splash window that the main window closes when it mounts, and the startup chime played through the CPAL
  engine from a bundled WAV asset.
- GitHub release checks parse tag, notes, assets and platform download links in Rust; preview and production releases
  are compared numerically.
- Help ▸ Suggestions & Fixes posts a validated report with OS and version metadata.

### Timeline and editing

- Edge auto-scroll while dragging: the playlist scrolls for clips, the loop bar and the playhead, and the piano roll
  scrolls in both directions for note moves and resizes. The dragged item stays under the pointer and the edge glows.
- Drags are coalesced into one project commit per animation frame, which removes the lag behind the pointer.
- Visible grab and resize handles, loop and playhead readouts, and grabbing cursors for every drag.

### Guided tour

- The tour is rebuilt around this app: transport, browser and packs, rack, steps, playlist, piano roll, mixer, bounce
  and files, audio and input, plugins, help and feedback. Thirteen stops, each highlighting its own target, with the
  replay entry points in Help and Settings.

### Composition and DSP modules

- Chord progression generator with pop/jazz/lo-fi/trap/house/cinematic/blues recipes.
- Velocity curve maths (linear, exponential, logarithmic, S-curve, compress).
- Spectral freeze/blur (rustfft) and a seeded granular engine, all covered by unit tests.

### Tests

- 239 unit tests in the audio crate, including WAV/FLAC headers, decode round-trips, tuner pitch, progression
  diatonicism, velocity curves, spectral freeze, granular grains, release JSON parsing, webhook payloads and pack
  scanning.

## 1.0.0 — 2026-11-10

**The first public Synthra release: a native studio, DAW interchange, autosave and accessibility.**

This is the first official release. Everything below shipped in this build; there was no earlier public version.

### Native audio engine (Rust)

- The desktop build plays through a native CPAL engine in Rust instead of Web Audio: a sample-accurate sequencer, 16 procedural synth voices, a 3-band EQ, compressor and limiter on the master chain. The web demo keeps the Web Audio fallback.
- **Transmitter**: transient/sustain split with hold and release detection; the two parts always sum back to the input.
- **Audio Logger**: the last 60 seconds of master output are kept in memory and can be written to a WAV file at any time.
- **Chord detection** in the piano roll, plus local in-key chord suggestions.
- **Clip gain, pan, pitch, stretch and fades** are applied by the native engine, with matching behaviour in the Web Audio fallback (pan is native-only).
- **Note names** and **clip normalisation** (individually or as a selection) are computed in Rust.
- **VST3/CLAP hosting** on Windows and macOS through an out-of-process plugin host with crash recovery. Not available on Linux, where the plugin browser still works.
- Local natural-language commands, all offline. No accounts, no cloud.

### Audio I/O and the Linux silent-audio fix

- **Audio tab device control**: every input and output CPAL reports is listed, and picking an output rebuilds the stream on that device via `select_audio_device`.
- **Linux silence fixed at the source**: playback looked fine (the step counter moved) while nothing was audible because ALSA's `default` PCM can be a null sink under PipeWire. The device picker now prefers the PipeWire/PulseAudio bridge on Linux, handles F32, F64, I16, I32 and U16 output formats, and logs the device, rate, channel count and estimated latency it actually opened.
- **Device hot-swap**: a stream error pauses playback, counts the error and reopens the system default, so unplugging headphones no longer ends audio for the session. The UI sees the swap count and the new device name.
- **Low-latency mode**: one toggle reopens the stream with the device's smallest buffer and shows the estimated latency in milliseconds.
- **Cue routing**: master is written to outputs 1/2 and the cue bus to 3/4 on interfaces with four or more channels, with its own level control.
- The audio callback prints its frame count and peak once a second, so a silent device can be diagnosed from a terminal.

### Mixing and DSP additions

- **True-peak limiter** with 4× oversampled inter-sample detection, now used as the stereo master limiter instead of the sample-peak limiter.
- **Mid/Side insert processor** with mid/side gain controls and buffer processing.
- **Dynamic EQ** whose band gain is driven by a sidechain input.
- **Spectral analyser** backed by `rustfft`, exposed to the UI as per-band magnitudes.

### Smart workflow and composition

- **Smart Humanize** applies a groove template (Straight, Laid back, Pushed, Shuffle) to timing and velocity. It is deterministic: the same notes and groove always give the same result, so it can be undone and repeated exactly.
- **Auto Gain Staging** computes per-source fader gains that leave -6 dBFS of headroom, ignoring silent sources.
- **Melody Generator** is a local rule-based composer: it starts on a chord tone, moves mostly by step, resolves leaps, arches the contour and ends on a chord tone, and the same seed reproduces the same melody.
- **Note Arpeggiator** is a held-note state machine in Rust with up/down/up-down/as-played orders, octave expansion and a gate length, rendered to a pattern on request.
- **Project Health Check** reports clipping, unused channels, missing samples, unloaded channels and high-CPU plugins.
- **Tap Tempo** derives BPM from tap times using the median interval, so a missed tap does not derail it.
- **Session recovery**: a background Rust thread writes a hidden `.recovery` snapshot at most every 30 seconds, atomically via a temporary file, and the Audio tab can restore or clear it.
- **Theme engine**: JSON theme files are validated in Rust (colours only, no injected declarations) and returned as `--variable` pairs for the UI.

### Mixing, automation and editing tools

- **Mixer routing** in Rust: free routing to any track, multiple sends, pre-fader sends, mute/solo and a sidechain ducker, with routing cycles refused instead of producing feedback.
- **Automation lanes** that drive any engine parameter: linear, hold, ease-in/out and S-curve segments, min/max re-ranging, looping and bipolar ranges.
- **Piano-roll tools**: strum (direction, tension, velocity), arpeggiate (up/down/up-down, rate, octaves), flam, plus twelve scales for highlighting and note snapping.
- **Playlist tools**: slice, chop, quantize clip starts, trim, duplicate and consolidate.
- **Modular effect graph** (Patcher-style): gain, low-pass, high-pass and drive nodes with summed fan-in, topological evaluation and cycle rejection.

### Studio

- Channel rack with step sequencer, per-channel knobs, audition previews and live meters.
- Playlist with pattern clips, a piano roll with velocity lane, and a routing mixer with buses, sends and eight native effects.
- Offline WAV bounce, mastering targets, **Fix My Mix** analysis with A/B, **Hum to Melody** and **Inspire Me**.
- Guided first-run tour and an in-app manual.

### Projects

- First launch opens a saved **Tutorial** project instead of a blank song.
- **Projects** dialog lists saved songs, opens old ones, starts new projects, saves the current song and deletes entries.
- The last project is restored on launch; the Tutorial project is built in and cannot be deleted.

### Desktop

- Tauri 2 shell (`src-tauri/`) with Linux (deb + AppImage), Windows (msi + nsis) and macOS (dmg) installers.
- Native project, song and sample file dialogs, plus reveal-in-folder, with browser fallbacks.
- Animated startup splash with a short, warm synthesized chime; the chime can be switched off in **Settings → Workflow**.
- Update banner and GitHub Releases check, plus **Help → Check for updates…**. Automatic launch checks have a real opt-out: when disabled, no request is made. The checker and Tauri endpoint now point at the actual `blsphmicwillow/Synthra` repository, and saved settings are migrated away from the old placeholder path.
- `.github/workflows/release.yml` builds all three platforms on every push to `main`; a `v*` tag publishes the release.
- **Arch Linux package** (`openbeats-bin`): the 1.0.0 AppImage extracts to `/opt/openbeats`, a `/usr/bin/openbeats` launcher is installed, and GTK, GStreamer, audio-server and icon dependencies are declared. Package revision 2 fixes the launcher path and makes the extracted tree readable by normal users. Install locally with `cd packaging/arch && yay -Bi .`; AUR publication steps are documented.
- **Installer audio runtime:** Linux AppImage builds now bundle GStreamer and the base/good/bad/ugly/libav audio plugins; `.deb` and `.rpm` packages declare the full GStreamer and PulseAudio/PipeWire dependency set. Windows installers embed the WebView2 offline runtime and bundle the VC runtime. CI extracts the AppImage and fails if the audio plugins are missing.
- **[docs/INSTALL.md](docs/INSTALL.md)** now covers Arch/AUR, AppImage, deb, RPM, Windows, macOS and source builds, with a README download matrix and FAQ.
- **Plugin library** (View → Plugin library…): a searchable browser with VST3/CLAP and vendor-style category filters (for example `Dynamics - Compressor`), backed by [`plugins/registry.json`](plugins/registry.json) and live GitHub Release metadata, with an offline bundled fallback and download links.
- **Synthra Gain** proof plugin in [`plugins/openbeats-gain`](plugins/openbeats-gain): a Rust `nice-plug` audio effect exporting both VST3 and CLAP, with a Linux release bundle and build script. Synthra 1.0.0 browses and downloads plugins; it still does not host them in the mixer.
- Community plugin submission template and registry validator (`npm run plugins:check`).

### Interchange

- **MIDI import/export** (SMF type 1) with one track per channel, tempo, programs and running-status parsing — works with
  reference DAW, Ableton, Logic, Cubase, Studio One, Bitwig and REAPER.
- **Ableton Live Set (`.als`) import**: gunzips the XML and rebuilds MIDI tracks, clips and notes as channels, patterns and
  playlist clips.
- **REAPER (`.rpp`) import and export**: tempo, tracks, MIDI items and note events round-trip as plain text.
- **Import / export song** dialog with a per-format matrix and honest fidelity notes; native binary save/open dialogs for MIDI.

### Sounds

- **Drag audio files anywhere** into the studio to create sampler channels; dropping several files imports them in one go.
- Dropping `.mid`, `.als`, `.rpp` or `.obeats` opens the song, with a visible drop target and clear feedback.
- One-shot import auto-tags tempo, brightness and instrument family, and keeps a session sample bank.

### Audio reliability

- Transport now refuses to turn green when the system blocks Web Audio; it reports the suspended context instead of showing a frozen playhead.
- Every audio start resumes WebKitGTK's pipeline with a bounded wait and a silent-buffer unlock, and the first Spacebar or pointer gesture unlocks audio.
- Linux packages now declare the GStreamer base/good/PulseAudio plugins that WebKitGTK needs for Web Audio output.

### Autosave

- Crash-safe local snapshots on a selectable timer: **2, 5, 10, 15, 30 or 60 minutes, or Never**.
- A final snapshot is written when the window closes, and the latest snapshot is restored automatically after a crash.
- **Save now** in Settings and the exact last-autosave time are always visible.

### Accessibility

- Screen-reader names and states for transport, workspace tabs, channel rows, step buttons, mixer controls and dialogs.
- Keyboard-operable knobs and faders: arrows, Page Up/Down and Home/End change values, with spoken current values.
- Reduce motion, reduce transparency, high contrast, visible focus rings, interface scale and density settings.
- ARIA live regions announce hints, saves and errors without stealing focus; a skip link reaches the workspace.

### Performance

- Dialogs, the command palette and the changelog are **code-split**, so the initial studio bundle is smaller.
- Workspace panels are memoised, so theme, dialog and settings changes do not rerender the rack, playlist or mixer.
- Playhead painting stays on `requestAnimationFrame` and only updates when the step changes.

### Interface fixes

- **Undo/redo is global** across the studio, including when a dropdown has focus; `Ctrl/Cmd+Z`, `Ctrl/Cmd+Shift+Z` and `Ctrl/Cmd+Y` work from the playlist, rack, piano roll and mixer.
- Select and option text is explicitly themed against its background, with `color-scheme` set for light and dark themes so native menus never inherit white-on-white or white-on-dark text.
- **Discord Rich Presence** toggle in Settings → Workflow. It now uses Synthra' built-in Discord application ID (`1569568675198140446`), reports “Making a beat..” with the current project name, and clears the presence when switched off.

### Interface

- Classic / Modern interface modes over the same theme tokens.
- Eleven themes, including Glass and Liquid Glass in light and dark variants, plus Studio 2006.
- Colour editor with a colour wheel, HEX field and R/G/B inputs for every theme token, glass toggle and JSON import/export.
- Command palette (Ctrl/Cmd+K) covering transport, views, channels, audio tools and project actions.

### Workflow research

- Added project-wide **key detection** (major/minor profile) to the piano roll toolbar.
- Rounded playlist clip edges for clearer section boundaries, a recurring Ableton user request.
- Audited current reference DAW and Ableton requests; already covered: dynamic mixer tracks, loop/chord generation,
  command palette, device A/B, browser and project portability through `.obeats`. See `docs/RESEARCH.md`.

### Design

- Glass reworked after comparing it with Apple's Liquid Glass guidance: near-opaque content panels, frosted chrome,
  specular rims and edge depth, plus a solid fallback when `backdrop-filter` is unavailable.
- `docs/GLASS.md` records the comparison and the remaining gaps; `docs/EXCHANGE.md` records format fidelity.

### Compatibility notes

- Third-party **VST3/AU hosting is not included** in 1.0.0. The plugin library and Synthra Gain prove discovery, packaging and download; a native plugin host and audio bridge need per-platform SDK work that is not part of this release.
- reference DAW `.flp` is a proprietary binary event stream, so reference DAW projects travel through MIDI rather than `.flp`.
- The **Rust/CPAL audio migration plan** is published in `docs/RUST_AUDIO.md`. 1.0.0 still renders with Web Audio; a
  native engine requires ALSA development headers (and equivalent platform work) plus the staged port described there.
