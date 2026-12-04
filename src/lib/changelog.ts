export interface ChangelogEntry {
  version: string;
  date: string;
  headline: string;
  groups: { title: string; items: string[] }[];
}

/**
 * The Changelog tab reads this list. Keep the newest entry first and bump
 * APP_VERSION in version.ts with every release.
 */
export const CHANGELOG: ChangelogEntry[] = [
  {
    version: '1.1.3',
    date: '2026-12-04',
    headline: "Synthra 1.1.3: a new native desktop app built on GPUI with signed self-updates, knobs and faders you can scroll, pan automation and CLAP plugins in exports, and the OpenBeats name retired for Synthra.",
    groups: [
      {
        title: "Synthra desktop app",
        items: [
          "A new desktop app built on GPUI ships next to the existing one: the same studio, drawn natively on the GPU instead of in a web view. Every view, dialog and tool is there: channel rack, piano roll, playlist, mixer with effects and routing, Session view, history, analyzer, exports, CLAP plugins, the Projects hub and the helpers (Fix my mix, Hum to melody, Inspire, Learn).",
          "It updates itself: a newer build is offered in the strip under the top bar, checked against the release signing key before it is installed, and the app restarts into it with your unsaved work offered back.",
          "Download `synthra-gpui-<platform>.gz` from the release, unpack it and run the program inside.",
        ],
      },
      {
        title: "Knobs and faders",
        items: [
          "Scroll over any knob, fader or value box to raise or lower it; hold Shift for finer steps. The tempo moves one BPM per wheel notch.",
        ],
      },
      {
        title: "Pan automation and plugins in exports",
        items: [
          "Pan lanes now play in the native engine and in exports, not only volume lanes, and each mixer strip's pan applies everywhere.",
          "CLAP plugin inserts are heard in exported files on Linux: offline renders wait for the plugin instead of skipping it.",
        ],
      },
      {
        title: "Name and startup",
        items: [
          "OpenBeats is now **Synthra** everywhere, including the GitHub repository (`blsphmicwillow/Synthra`; old links redirect) and the installer file names. Projects, settings and installed copies carry over unchanged.",
          "The splash screen is gone; the studio opens straight away.",
        ],
      },
      {
        title: "Audio engine load meter",
        items: [
          "The desktop app's top bar shows how hard the audio engine is working: the share of each buffer period spent rendering, with the worst block in the tooltip. It turns amber at 60% and red at 90%; above 100% the sound glitches, so raise the buffer size or freeze tracks.",
        ],
      },
      {
        title: "Groove extraction",
        items: [
          "Take the feel of something played by hand: select notes in the Piano roll and choose **Tools → Groove → Extract groove from selected notes**, or right-click a Playlist audio clip → **Extract groove** to take it from the clip's hits. The groove keeps how late or early each 16th lands and how hard it hits, and is saved with the project.",
          "**Tools → Groove** applies any saved groove, or the built-in **Swing 16**, **Laid back** and **Pushed** shapes, to the selection at 100% or 50%, or to every channel of the pattern at once, as one undo step.",
          "Nested menu flyouts keep opening to the left once there is no room on the right, instead of covering the menu they came from.",
        ],
      },
      {
        title: "MIDI capture",
        items: [
          "Played something good without recording? The **⟲** button in the top bar (or **Capture the last phrase you played** in the command palette) writes your last phrase into the current pattern on the selected channel, as one undo step. It works for MIDI keyboards and the computer keyboard.",
          "Synthra remembers the last few minutes of notes you play while not recording; the badge shows how many. A pause with no keys held starts a new phrase, and Capture keeps only the newest one.",
          "Played with the transport stopped, the phrase starts at the top of the pattern and keeps its timing at the project tempo, growing the pattern up to 8 bars if it needs room. Played while the song runs, notes land where you played them, wrapping around the pattern.",
        ],
      },
      {
        title: "Portable projects",
        items: [
          "**File → Collect & save with media…** writes one `.obeatspack` file holding the project, every audio clip and frozen-strip recording, and the one-shot samples loaded on channels. Open it on another computer (File → Open project…) and everything plays straight away.",
          "Reopened projects now decode their audio clips at once, so they draw and play without re-importing anything. Before this, only export reloaded them.",
          "When a project points at audio this computer does not have, a notice says how many files are missing, and **File → Relink missing media…** lets you pick files: they are matched by name, stored, and every clip that used them is updated in one undo step.",
        ],
      },
      {
        title: "Playlist folders",
        items: [
          "Group Playlist tracks into **folders**: right-click a track → **Folder** → **New folder with this track**, then add others the same way. Members sit together under a header row with their own colour stripe.",
          "Collapse a folder to hide its tracks; the header keeps a mini overview of every member's clips. The folder's **M** and **S** mute or solo all members, and **Ungroup** puts the tracks back as they were. Every change is one undo step.",
          "Tracks can now move down as well as up. Moving or deleting a track now carries its audio clips and its Session view column along. Before this, only pattern clips followed.",
        ],
      },
      {
        title: "Step chance, ratchets and conditions",
        items: [
          "Right-click a lit step in the Channel rack for **Chance** (100/75/50/25/10%), **Ratchet** (×2 to ×8 retriggers inside the step) and **Condition** (play only on loop 1 of 2, 2 of 4, 8 of 8 …). The step's lit part shows its chance and a corner tag shows a ratchet or condition.",
          "Chance is seeded, so playback, the desktop engine and every export play the same take. **Re-roll chance steps** in the same menu rolls them all again, as one undo step.",
          "Right-clicking a step no longer clears the whole channel straight away; **Clear notes in this pattern** is in the step menu instead.",
        ],
      },
      {
        title: "Engine parity",
        items: [
          "The desktop engine now swings odd 16ths exactly as the browser engine and WAV export do. It used to ignore **Swing**.",
          "Notes between grid lines (1/32, 1/64 and triplet positions from the piano roll) now start on time in both engines. The browser engine skipped them, and the desktop engine rounded them to the nearest 16th.",
        ],
      },
      {
        title: "Session view",
        items: [
          "**Follow actions**: right-click a slot → **Follow action** to make a track move on by itself after 1, 2, 4, 8 or 16 bars: to the next or previous slot (wrapping round), the first, a random one, any other one, the same slot again, or stop. Slots show their action as a small badge, and a launch you queue yourself always wins.",
          "**Capture to Playlist** records a performance: arm it, launch slots and scenes (follow-action moves count too), and when you stop, every clip you played lands in the Playlist after the existing arrangement, on a bar line, as one undo step.",
          "Context-menu submenus open again. Rows with a ▸ (the Piano roll's Quantize, Arpeggiate and Velocity ramp, and the new Follow action) never showed their items; they now open on hover or click, and → / ← / Escape move in and out of them from the keyboard.",
        ],
      },
    ],
  },
  {
    version: '1.1.2',
    date: '2026-12-03',
    headline: "Everything shipped through automatic updates since 1.1.1: a Session clip launcher, MIDI keyboard and audio recording, a master analyzer, stem export, sidechain ducking and more, plus four new languages and a rewritten tour.",
    groups: [
      {
        title: "Fixed",
        items: [
          "The top bar fits the window again. Between 1024 and 1919 px wide it ran wider than the screen, so Bounce, Plugins, Settings and Help scrolled out of reach (at 1440 px the bar needed about 1710 px). It now sheds the GPL chip, the logo wordmark, the Bounce and Plugins labels (their icons stay), the time signature and undo/redo, in that order, as the window narrows.",
          "Stem export keeps sidechain ducking. Each stem used to derive its ducks from its own muted copy of the song, where the key strip is silent, so a ducked stem lost the pump and no longer summed to the mix. The schedule now comes from the whole song, and a frozen key strip leaves stems un-ducked exactly as it leaves the mix. Soloing a channel no longer removes the pump either, since stems ignore solos.",
          "Song export now honours each mixer strip's fader, pan, mute and solo. Before this, the offline render (browser WAV export, and desktop export of projects without CLAP inserts) started every strip at unity, centred and unmuted. Only automated faders and pans were applied.",
        ],
      },
      {
        title: "Languages",
        items: [
          "Four new interface languages: **Português (Portugal)**, **Русский**, **Türkçe** and **한국어**, for fourteen in all. Every string in the app, including the new tour, is translated, and the coverage test now guards all thirteen translations.",
        ],
      },
      {
        title: "Tutorial",
        items: [
          "The guided tour is rewritten for today's Synthra: 16 steps now cover recording and count-in, the step graph, piano roll tools and chord stamps, audio-clip slicing and stem separation, the Session view, sidechain ducking and folders, MIDI keyboards and MIDI learn, the master analyzer and reference track, stem export and automatic updates.",
          "The tour is translated into every interface language, highlights the Record button, Session view, master meter and Settings button it talks about, and renders keys as keycaps.",
        ],
      },
      {
        title: "Changelog tab",
        items: [
          "The Changelog tab now opens with **In this build**: everything that arrived through automatic updates since the last numbered release, generated from the same notes as `CHANGELOG.md` so the two cannot drift.",
        ],
      },
      {
        title: "Recording count-in",
        items: [
          "**Recording count-in** in Settings → Audio → MIDI adds one or two bars of clicks before a take: arm Record (or the 🎙 button), press Play, and the countdown runs beside the Play button before the take starts.",
          "Play or Stop during the count-in cancels it, including clicks that have not sounded yet, so a false start costs nothing. Session launches and playback that is already rolling never count in.",
        ],
      },
      {
        title: "Piano roll",
        items: [
          "Select many notes: Shift+drag a box, Shift+click to add or remove, Ctrl+A for all. Drag or resize the whole selection at once.",
          "Copy, cut, paste and duplicate notes (Ctrl+C / X / V / D), delete with Delete, nudge with ←/→ and transpose with ↑/↓ (Shift for an octave).",
          "A **Tools** menu works on the selection (or every note): quantize at 100% or 50%, humanize, legato, chop, glue, strum, arpeggiate (up, down, up and down), flip in time or pitch, velocity ramps and snap to scale. Each is one undo step.",
          "**Ghosts** shows the other channels' notes in the pattern behind the one you edit.",
        ],
      },
      {
        title: "Chord stamps",
        items: [
          "A **stamp** menu in the piano roll toolbar turns each click into a whole chord: major, minor, diminished, augmented, sus2, sus4, major 7, minor 7, dominant 7, add 9, minor 9, power and octave.",
          "**Triad in key** and **Seventh in key** stack thirds from the selected key and scale, so clicking each degree gives its diatonic chord (C, Dm, Em… in C major). A click off the scale snaps down onto it. A stamped chord is one undo step.",
        ],
      },
      {
        title: "Sidechain ducking",
        items: [
          "Any mixer insert can **duck from** another one (in the strip inspector, next to sends), the classic kick-pumps-the-bass sound. A **Duck** knob sets the depth (up to -20 dB), and a ⇣ marks ducked strips.",
          "The desktop engine follows the key strip's level sample by sample (3 ms attack, 120 ms release, -30 dB threshold). Its sidechain ducker was already in the Rust mixer but never connected; it now runs during playback. Web Audio has no sidechain input, so it dips on every note the key strip's channels play, live and in exports and stems.",
        ],
      },
      {
        title: "Reference track",
        items: [
          "The master analyzer has a **Reference** row. **Load reference…** takes a finished song (WAV, MP3, OGG, FLAC), measures its integrated loudness, and renders your mix offline to measure it too.",
          "**A · Mix / B · Reference** flips between them while the transport plays: B silences the mix and plays the reference from the song position, and A brings the mix back. **Match loudness** turns the reference up or down to your mix (shown in dB, up to ±24 dB), so you compare the balance instead of the volume. **Re-measure mix** updates the match after you change the mix.",
          "The reference is not saved with the project. It plays through the system's default output, which can differ from the native engine's device, and the analyzer keeps measuring the mix, so it reads silence while B is on.",
        ],
      },
      {
        title: "Step graph",
        items: [
          "**Graph** in the channel rack header opens a velocity lane under the selected channel's steps. Drag across it to draw velocities. A fast sweep fills every step it passes, Alt+click resets a step to 85%, and ↑/↓ nudge a focused bar.",
          "Each bar sets every note that starts on that step, so chords move together. Empty steps have no bar, and a whole drag is one undo step.",
        ],
      },
      {
        title: "MIDI learn",
        items: [
          "Right-click a mixer fader or pan knob, or the channel Vol, Pan or Tone knob, and choose **Link to MIDI controller**. The control pulses until you move a knob or fader on your hardware, and that CC (on that MIDI channel) drives it from then on.",
          "Linked controls show a small dot and their CC in the tooltip. **Remove MIDI link** in the same menu unlinks one. Links are saved with the project, and a sweep of controller moves is one undo step.",
          "The links change the project like the on-screen controls. During desktop (native) playback only the master fader is applied live, as with the mouse; the rest applies on the next Play.",
        ],
      },
      {
        title: "Stem export",
        items: [
          "**Export stems** in the Export audio dialog renders one 32-bit float WAV per mixer insert that has channels on it, plus one for the Playlist's audio clips, and saves them as a single `.zip`.",
          "Each stem is the full song with every other channel muted, solos ignored and the master inserts bypassed, so the stems line up from bar 1 and sum back to the pre-master mix. Frozen inserts use their freeze. Every stem is padded to the same length.",
        ],
      },
      {
        title: "Session view",
        items: [
          "A new **Session** tab is a clip launcher. Columns are Playlist tracks and rows are scenes. Put a pattern in any slot from its menu, then click to launch it.",
          "Launches wait for the next bar, beat or 1/16 (your choice). Each track plays one slot at a time, looped from where it started. **▶ scene** launches a whole row, ■ stops one track, and **Stop all clips** stops them all on the boundary.",
          "The slot grid is saved with the project. Session playback runs on the Web Audio scheduler, also in the desktop app, because launches change what plays while it runs.",
        ],
      },
      {
        title: "Slicer",
        items: [
          "**Slice…** on any Playlist audio clip cuts it into separate clips at its transients (with a sensitivity control) or every 1/16 to 1 bar. The waveform preview shows each cut before you commit.",
          "**Snap slices to** a 1/16, 1/8 or 1/4 grid moves each slice onto the beat without stretching it, which tightens a loose drum loop. Slicing is one undo step, and the slices play on both engines like any other clip.",
        ],
      },
      {
        title: "Master analyzer",
        items: [
          "A floating **Master analyzer** (click the master meter, or **View → Master analyzer**) stays open while you work. It shows a log-frequency spectrum with peak hold and a stereo field (goniometer).",
          "Loudness to ITU-R BS.1770 / EBU R128: momentary, short-term and gated integrated LUFS, plus how far the integrated value sits from your export mastering target. It also shows sample peaks per side and phase correlation.",
          "It works on both engines: the desktop reads the native engine's rendered master, and the browser taps the Web Audio master bus.",
        ],
      },
      {
        title: "Audio recording",
        items: [
          "Record audio straight onto the Playlist: arm **Record** and the 🎙 button next to it, then roll. When you stop, the take becomes an audio clip where recording began, on the first track that is free over its length (a new track if none is). Undo removes it.",
          "The desktop app records through the native input stream (choose the device in **Settings → Audio**); the web build uses the browser microphone with echo cancellation, noise suppression and auto-gain off, so instruments and vocals stay untouched.",
        ],
      },
      {
        title: "MIDI keyboard",
        items: [
          "Play the selected channel from any MIDI keyboard, at the played velocity, held until you let go. The sustain pedal works too. The desktop app reads MIDI natively on Windows, macOS and Linux; the web build uses Web MIDI.",
          "With Record armed and the transport running, played notes are written to the current pattern with their real length and velocity, snapped to the grid if you like. Each take is one undo step.",
          "**Settings → Audio → MIDI keyboard** turns input on or off, picks a device (or all of them) and sets snapping.",
        ],
      },
      {
        title: "Mixer",
        items: [
          "Mixer folders: group strips under collapsible headers, then rename, recolour, mute, solo or freeze the whole folder in one action. Collapsed folders are saved with layouts.",
          "Strip freeze: freeze a channel-fed strip in Song mode so its channels and inserts render once and play as audio, while the fader, pan, mute, solo, sends, routing and automation stay live. An out-of-date freeze keeps playing with a badge until you refreeze it.",
          "Convert a frozen strip to a Playlist audio clip, or unfreeze it to return to live instruments. Missing frozen media falls back to live for that playback pass.",
        ],
      },
      {
        title: "Updates",
        items: [
          "Synthra updates itself: on launch it downloads the newest build in the background, checks its signature, installs it and reopens, on Windows, macOS (Apple silicon and Intel) and Linux. It never restarts while you are working; a **Restart now** banner appears instead and the update installs when you quit.",
          "Fixes reach you without a version bump: every build has a build number, shown in Settings → Updates.",
          "Turn it off in Settings → Updates → **Install updates automatically**.",
          "If an update ever fails to start twice, automatic updates pause and the app tells you.",
          "Settings → Updates shows when the last check ran and offers a **Report a problem** link that opens the GitHub issue form with your version and build filled in.",
          "A failed install keeps the update offer and its message, instead of hiding both.",
          "Quitting right after an update is no longer counted as a failed start, so a healthy build does not pause automatic updates.",
          "The update feed takes its version from `src-tauri/tauri.conf.json` and keeps the two previous builds' packages, so a download already in progress can finish.",
        ],
      },
      {
        title: "Community",
        items: [
          "**Discord support** in the Help menu, Settings → Open source, the README and the GitHub New issue page.",
        ],
      },
    ],
  },
  {
    version: '1.1.1',
    date: '2026-12-02',
    headline: 'Audio-clip editing: stretch, pitch, noise reduction, a spectral editor and stem separation, plus six new languages and Intel Mac builds.',
    groups: [
      {
        title: 'Audio clips',
        items: [
          "Process audio on any Playlist audio clip: time stretch (pitch preserved), pitch shift (length preserved), noise reduction, amplify, invert polarity and remove DC offset.",
          "Spectral editor: see a clip as a spectrogram, drag a box over a sound and turn just that region down (or up).",
          "Separate stems: split a clip into drums, bass, vocals and other on four new tracks, on your device, with no model download.",
          "Every edit runs off the UI thread, renders new audio that the browser and desktop engines play identically, and one Undo restores the original.",
        ],
      },
      {
        title: 'History',
        items: [
          "Compare any snapshot with the current project and see what changed: tempo, channels, notes, clips, markers and mixer.",
        ],
      },
      {
        title: 'Languages',
        items: [
          "Six new interface languages: Italiano, Português (Brasil), Nederlands, Polski, 日本語 and 简体中文, alongside English, Español, Français and Deutsch.",
          "The language picker is easier to find: View → Language…, a command-palette entry, and the English word “Language” beside the translated label.",
          "The hint bar, update banner, theme colour editor, Inspire Me and History are now translated.",
        ],
      },
      {
        title: 'Platforms',
        items: [
          "Intel Macs get their own DMG, next to Apple silicon, Windows and Linux.",
          "Every pull request now builds and tests Linux, Windows, macOS (Apple silicon) and macOS (Intel).",
        ],
      },
      {
        title: 'Fixes and maintenance',
        items: [
          "RUST_LOG=debug now prints the audio-flow diagnostic line it promised (device, rate, buffer, callbacks, peak) every 5 seconds.",
          "The README no longer says Linux CLAP plugins are unrouted; only Windows and macOS inserts are.",
          "Build toolchain moved to Vite 8 and Vitest 5; npm audit reports no vulnerabilities.",
          "Discord Rich Presence updated to 1.1.",
        ],
      },
      {
        title: 'Credits',
        items: [
          "Lizard (lizardman124) is credited as one of Synthra’ main developers.",
        ],
      },
    ],
  },
  {
    version: '1.1.0',
    date: '2026-11-15',
    headline: 'Linux CLAP plugins now reach the mixer, hosted in a supervised helper.',
    groups: [
      {
        title: 'Plugin hosting',
        items: [
          'Linux CLAP effects are routed per strip into the native mixer, so loading one changes what you hear.',
          'Hosting is supervised: the helper runs out of process and the audio callback only exchanges fixed-size blocks through a real-time safe bridge.',
          'A plugin that fails to load, stalls or exits is reported and isolated, and the rest of the project keeps playing.',
          'Plugin latency is measured and compensated; parameter changes and state are saved with the project and restored on load.',
          'A native editor-window path opens plugin UIs without blocking audio.',
        ],
      },
      {
        title: 'Fixes',
        items: [
          'Windows: the X11 window handle conversion used the wrong integer width, which broke the desktop build.',
          'CI: the Linux audio capture check is more reliable, and all five checks pass.',
        ],
      },
      {
        title: 'Status',
        items: [
          'The release gate for 1.1.0 is automated: five CI checks on the merged commit. No hardware report is attached to this version yet.',
        ],
      },
      {
        title: 'Not in this release',
        items: [
          'Windows and macOS plugin inserts are still not routed into the audio callback.',
          'Playlist audio clips, per-clip effects and pan automation remain Web Audio only.',
        ],
      },
    ],
  },
  {
    version: '1.0.9',
    date: '2026-11-12',
    headline: 'Audio reliability: the app tells you why it is silent, and Linux packages install the bridge.',
    groups: [
      {
        title: 'Linux audio',
        items: [
          'Deb and RPM packages now depend on the ALSA sound-server bridge (pipewire-alsa or libasound2-plugins); without it the app opened a null device and stayed silent with no error.',
          'The device picker only hides the generic ALSA entries when a pulse or pipewire PCM really exists, so a missing bridge can no longer hide the outputs that work.',
          'Raw ALSA names read "ALSA default" and "ALSA system default" instead of the backend string.',
          'A rejected low-latency buffer retries at the device default instead of failing the stream, and sample previews follow the saved sink like project playback does.',
          'A stalled stream no longer reopens forever with the same buffer: the watchdog asks for 256, then 512, then 1024 frames, allows three reopens in 30 s, then stops with a persistent error and the stats.',
          'Each reopen is logged with its reason, the gap since the last callback and both buffer sizes; the count is in Stream health and Copy diagnostics.',
        ],
      },
      {
        title: 'Diagnostics',
        items: [
          'Settings → Audio shows stream health: callbacks, peak, rebuild count, stream errors and the last error.',
          'The Test tone reports healthy, stalled or silent, with advice that differs for Linux, Windows and macOS.',
          'Audio failures now appear as a toast with the engine message, with repeated identical failures collapsed into one.',
          'A one-time Linux notice appears when a sound server runs but ALSA has no bridge device.',
          'Copy diagnostics puts the host, device, sink, buffer, callback, deadline and stall-reopen numbers on the clipboard in one block.',
          'The desktop build no longer opens a Web Audio output beside the native stream; Web Audio is created on demand by the features that need it.',
          'Confirmed on one machine (Arch, PipeWire, Bluetooth A2DP): the stall/reopen loop is gone. Windows, macOS, PulseAudio-only Linux and the experimental no-libva AppImage are not yet verified on hardware.',
        ],
      },
      {
        title: 'Browser preview',
        items: [
          'The browser build auditions loaded samples through Web Audio.',
        ],
      },
      {
        title: 'Build and CI',
        items: [
          'Pull requests typecheck and build the web app and compile the native and desktop crates on Ubuntu 22.04 and Windows.',
          'A headless audio smoke test renders a fixed project offline and fails if it is silent.',
        ],
      },
      {
        title: 'Not in this release',
        items: [
          'Plugin hosting is unchanged: hosting on Linux is still unavailable and inserts are not routed into the native callback, so plugins are not described as working in the mixer.',
          'Playlist audio clips, automation and the modular effect graph remain Web Audio only.',
        ],
      },
    ],
  },
  {
    version: '1.0.8',
    date: '2026-11-11',
    headline: 'Persistent audio settings and human-readable Linux audio devices.',
    groups: [
      {
        title: 'Audio settings',
        items: [
          'Output and input choices, low-latency mode, cue level and input monitor level are saved with your settings and restored on launch.',
          'The saved output and latency are applied before the startup chime and before the first playback; a missing device falls back to the system default.',
          "The playback hint shows the chosen device's friendly label instead of the raw CPAL backend name.",
        ],
      },
      {
        title: 'Linux audio devices',
        items: [
          'PipeWire/PulseAudio sinks show their real descriptions, including Bluetooth/BlueZ, HDMI/DisplayPort (screen) and USB outputs.',
          'ALSA card names are read from /proc/asound/cards; generic default, pulse and pipewire entries no longer hide the actual endpoint.',
          'Selecting a PipeWire/Pulse sink routes the stream with PULSE_SINK/PIPEWIRE_NODE and restores the previous environment after opening.',
          'Devices that default to an unsupported I24/U24 format fall back to a supported format; I8/U8 output is also accepted.',
        ],
      },
      {
        title: 'Audio recovery',
        items: [
          'The selected output is retained when a stream fails, so a Bluetooth headset is not replaced permanently by a fallback device.',
          'A recreated BlueZ sink is matched by Bluetooth address, including the change from bluez_sink…a2dp_sink to bluez_output…1.',
          'PipeWire/PulseAudio route changes, stalled callbacks, changed defaults and returning Windows/macOS/raw ALSA devices reopen the stream.',
          'Native playback resumes at the last rendered step after a rebuild, preserving the cue level.',
        ],
      },
      {
        title: 'Verification',
        items: [
          'Added settings migration, immediate-persistence, BlueZ alias and cross-platform device-return tests.',
        ],
      },
    ],
  },
  {
    version: '1.0.7',
    date: '2026-11-11',
    headline: 'Native mixer inserts and routing, plus Linux master-volume control.',
    groups: [
      {
        title: 'Native mixer',
        items: [
          'All fourteen insert types now run in the Rust/CPAL callback: 3-band and 10-band EQ, compressor, limiter, reverb, delay, drive, filter, chorus, phaser, bitcrusher, tremolo, auto pan and ring modulator.',
          'The insert rack has Chain and Effects tabs; browse every effect by category and add it to the selected strip.',
          'Per-strip routes, sends, mute/solo and volume automation execute in the native callback.',
        ],
      },
      {
        title: 'Linux master volume',
        items: [
          'The master volume knob now sends live gain changes to the native CPAL engine instead of only changing the saved project.',
          'Starting playback adopts the project master gain, so the saved volume is audible immediately.',
        ],
      },
      {
        title: 'Playlist',
        items: [
          'Fade handles remain available on selected pattern and audio clips; drag either handle or use the context-menu crossfade.',
          'Playlist audio clips, per-clip effects and pan automation remain Web Audio only.',
        ],
      },
    ],
  },
  {
    version: '1.0.6',
    date: '2026-11-11',
    headline: 'Arrangement markers for faster song navigation and section loops.',
    groups: [
      {
        title: 'Playlist markers',
        items: [
          'Add named markers at the playhead from the playlist toolbar or with F6.',
          'Click a marker to jump to it, drag it to move it, double-click to rename it, or right-click to loop to the next marker.',
          'Alt+Left and Alt+Right jump to the previous and next marker without changing the loop.',
          'Markers are stored in the .obeats project and normalized when older projects load.',
          'Pattern and audio clips have visible fade handles; a selected clip also exposes gain, pan and fade controls in the inspector.',
          'Right-click an overlapping clip to create a one-click crossfade with the next clip.',
          'Browser samples can be dragged straight onto a playlist lane, and pointer drags no longer select surrounding UI text.',
          'Offline export now includes playlist audio clips and rehydrates their media when a saved project is bounced in a fresh session.',
          'Mixer volume and pan automation lanes with linear, hold and smooth segments, editing in the mixer and offline-bounce support.',
          'Tempo-synced automation presets for a four-bar fade-in, 1/8 tremolo and 1/4 ducking pulse.',
          'The tutorial welcome title and native splash read the package version, so both always match the release.',
          'Split the selected pattern or audio clip at the playhead; outer fades and media are preserved.',
          'Reverse and peak-normalize audio clips. ENGINE: Web Audio only, with the same processing in live playback and offline bounce.',
          'Audio clips keep a source offset, so splitting resumes the right-hand half at the cut point and the waveform follows the segment.',
          'Slip-edit audio clips with Alt-drag or the inspector Slip field, moving the source window without moving the timeline clip. ENGINE: Web Audio only.',
          'Copy, cut and paste pattern or audio clips at the playhead with Ctrl/Cmd+C/X/V; Shift+Arrow nudges selected clips.',
          'Shift/Cmd-click selects several clips; batch gain, fades and quantize apply to the whole selection as one undo step.',
          'Linked channel creation builds the instrument channel, playlist track and mixer strip together with shared naming and automatic routing.',
          'Relink an existing channel to a fresh playlist track and mixer strip from the rack menu; inserts, sends, gain, pan and group move with it.',
          'Save any strip insert chain as a template from the mixer Chains menu and recall it on any other strip, including the master.',
          'Named workspace layouts in Settings store panel widths, browser visibility, the active view and collapsed mixer groups, and restore them with one click; saved layouts are also listed in the View menu, with a tick on the active one.',
          'Added ten original Web Audio instruments: Anvil (modelled drum), Prism (additive), Sundial (analog poly), Cordwood (physical string), Vector Nine (FM hybrid), Acid Well (resonant bass), Dice (generative), Dust Devil (granular), Chatter (formant voice) and Hammer Felt (felted piano). Each preset has both a native Rust/CPAL voice and a Web Audio voice.',
          'Added a one-by-one purpose map for the 39 instruments on FL Studio editions: original Synthra engines and names, no copied names or DSP.',
          'Added Glass Keys, an original inharmonic bell instrument implemented in both the Rust/CPAL and Web Audio engines.',
          'Added Velvet Choir (additive formant pad) and FM Bass (two-operator sine bass), both in the Rust/CPAL and Web Audio engines.',
          'Added original chorus, phaser and bitcrusher inserts. Web Audio only, and included in offline bounces.',
          'Added tremolo, auto pan and ring mod inserts. Web Audio only, and included in offline bounces.',
          'Help ▸ Learn opens a walkthrough of every module plus a complete first-song path. It is lazy-loaded, works offline and keeps completion on this device.',
          'The playhead paints at display refresh rate without a store update per frame, and Web Audio seeks no longer restart the transport.',
          'Automation is Web Audio only: native CPAL playback ignores it, so projects with automation points use the Web Audio transport and the mixer labels that limit.',
          'Fixed offline export using pattern-local steps instead of absolute song steps, so later arrangement clips no longer collapse toward the start of the bounce.',
        ],
      },
      {
        title: 'Interchange and engine split',
        items: [
          'REAPER .rpp export now writes markers and .rpp import reads them back.',
          'Markers are timeline data only: they do not change the audio path. Pattern clips keep the Rust/Web Audio split, and playlist audio clips remain Web Audio only with native playback pending.',
        ],
      },
    ],
  },
  {
    version: '1.0.5',
    date: '2026-11-11',
    headline: 'Playlist audio clips, honest engine docs and an automated theme audit.',
    groups: [
      {
        title: 'Playlist audio clips (Web Audio only)',
        items: [
          'Drop a WAV, MP3, OGG, FLAC or AIFF file on a playlist lane to get an audio clip with a waveform, gain, pan, fades and loop controls.',
          'Clips follow the loop region: a wrap resumes at the wrapped offset instead of going silent.',
          'Waveforms build as a peak pyramid in a Web Worker with progressive level-of-detail, so a five-minute 48 kHz file does not block the UI.',
          'Media bytes are SHA-256 addressed in the WebView IndexedDB; native app-data persistence is planned for 1.1.',
          'This is Web Audio only: the Rust/CPAL engine has no audio-clip voice, and the playlist says so.',
        ],
      },
      {
        title: 'Documentation corrections',
        items: [
          'CPAL runs the transport, 16 voices and the master EQ → compressor → limiter; reverb, delay, drive, filter and the 10-band EQ are Web Audio only.',
          'Mixer routing, automation lanes and the modular effect graph are tested in Rust but not wired into the CPAL callback.',
          'Desktop playback and offline bounce can diverge, and per-clip pan is per-note in Rust versus channel pan in Web Audio.',
          'Plugin hosting exists on Windows/macOS out-of-process, but inserts are not routed into the audio callback and Linux hosting is unsupported; loading plugins into the mixer is still not implemented.',
        ],
      },
      {
        title: 'Quality',
        items: [
          'scripts/qa-visual.mjs measures WCAG contrast for 11 themes × 2 interface modes and writes docs/QA_THEMES_1.0.5.md with screenshots.',
          'All 22 combinations pass WCAG AA after a small --dim adjustment on Mint Studio and Studio 2006.',
          'Vitest covers playlist audio clips and pack import, and a root Cargo workspace makes cargo test -p openbeats work from the repository root.',
        ],
      },
    ],
  },
  {
    version: '1.0.4',
    date: '2026-11-10',
    headline: 'Working microphone capture on Windows and macOS.',
    groups: [
      {
        title: 'Audio input',
        items: [
          'Windows input enumerates every CPAL host, prefers WASAPI and falls back to ASIO when the installed build provides it.',
          'Input streams use the device native F32, I16 or U16 sample format and channel count instead of assuming the defaults.',
          'A failed Windows microphone stream reports “Microphone access denied. Please check Windows Privacy Settings.”',
          'macOS declares NSMicrophoneUsageDescription, opens the CoreAudio host explicitly, and points a missing device to System Settings → Privacy & Security → Microphone.',
          'Device enumeration now returns separate inputs and outputs and hides endpoints with no usable stream configuration.',
          'Input monitoring uses a dedicated 256-sample buffer, and recorded takes are written as 16-bit PCM WAV with hound.',
        ],
      },
      {
        title: 'Notes',
        items: [
          'Volim cried watching the programming. We felt that. The audio input bugs were rough. We fixed them.',
        ],
      },
    ],
  },
  {
    version: '1.0.3',
    date: '2026-11-10',
    headline: 'Crash-free pack importing, FL-style pack layouts and a transparent import report.',
    groups: [
      {
        title: 'Pack importing',
        items: [
          'Import Pack no longer crashes: the blocking picker and extraction run off the UI thread, cancellation is quiet, errors reach the UI, and an importer panic becomes an error instead of ending the app.',
          'Synthra detects its own manifest packs, FL-style category folders, generic one-shot zips and flat sample dumps, then categorises or auto-tags every sample.',
          'The import report lists samples by category, preset metadata, skipped files and reasons, warnings, archive sizes and a per-file log.',
          'Zips are validated before extraction: size, entry, 100× compression-ratio, traversal, absolute/backslash path, duplicate and symlink guards, plus an extension allow-list.',
          'Corrupt audio headers, oversized samples and non-UTF-8 filenames are reported without panicking; zip packs can be uninstalled from their recorded file manifest while source folders are left untouched.',
        ],
      },
      {
        title: 'Updates',
        items: [
          'The updater now selects the installer for the running package: AppImages are replaced in place and relaunched, deb/rpm packages open the system installer, Windows uses a detached helper to avoid file locks, and macOS opens the DMG without closing the app.',
          'Download URLs remain restricted to this repository, downloads are bounded, AppImage headers are validated before replacement, and update failures show the real error in the banner.',
          'The AppImage desktop entry includes X-AppImage-Version so desktop integration and update tools can read the installed version.',
        ],
      },
      {
        title: 'Linux AppImage compatibility',
        items: [
          'The rebuilt 1.0.3 AppImage includes X-AppImage-Version=1.0.3, has an executable payload and bundles no libfuse; it installs and lists correctly with Shelly 3.0.6 and 3.2.1, and its main window opens at 1440×900 in a fresh Linux display.',
          'Linux release builds request appimage, deb and rpm explicitly, and set NO_STRIP=1 so linuxdeploy cannot run an outdated strip binary over modern ELF payloads.',
          'On Arch, install FUSE 3 with sudo pacman -S fuse3, or use --appimage-extract-and-run if FUSE is unavailable.',
        ],
      },
      {
        title: 'FL Studio compatibility',
        items: [
          '.fxp presets expose plugin 4CC, name and parameter count as metadata; .fst presets are preview-only with readable strings; .flp projects are read-only pattern references.',
          'FL native and VST2 content is clearly labelled as not executable here, and the limitations are documented in docs/IMPORT_PACKS.md.',
        ],
      },
      {
        title: 'Tests',
        items: [
          'Adversarial tests cover empty and truncated zips, traversal, symlinks, compression bombs, the 10,000-entry limit, corrupt WAVs, oversized samples, non-UTF-8 names and FXP parsing.',
          'A Node test mocks a rejected import and asserts that the UI shows the error instead of failing silently.',
        ],
      },
    ],
  },
  {
    version: '1.0.2',
    date: '2026-11-10',
    headline: 'Auditioning through the engine, a draggable playhead, bundled MP3 export and a working updater.',
    groups: [
      {
        title: 'Auditioning and playback',
        items: [
          'Browser samples, channel-rack test notes and the metronome play through a dedicated CPAL preview voice that bypasses the sequencer, so they sound while the transport is stopped.',
          'Clicking an instrument fires a one-shot C4 note at velocity 100 through the native synth; a second click replaces the preview.',
          'The metronome is rendered in the audio callback, accented every 16 steps, and the engine picks up toggles without a restart.',
          'Seeking during native playback sends a seek command instead of stopping and restarting the stream.',
        ],
      },
      {
        title: 'Timeline and devices',
        items: [
          'A thicker, draggable playhead with a grab cursor: dragging updates the native playhead in real time, and the playlist and piano roll follow playback when it leaves the viewport.',
          'Friendly input and output device names by default. Dev Mode is off by default and reveals the raw ALSA/PipeWire strings, host API, channels and sample rates.',
        ],
      },
      {
        title: 'Export and files',
        items: [
          'MP3 export uses the bundled LAME encoder at 128/192/320 kbps instead of ffmpeg. WAV, 24-bit WAV and FLAC stay native; OGG and M4A use ffmpeg when installed.',
          'The desktop export command opens the native save dialog, and Save project as… writes .obeats files anywhere on disk.',
        ],
      },
      {
        title: 'Updates',
        items: [
          'The update button downloads the current platform installer, validates that it comes from this repository’s GitHub releases, marks the Linux AppImage executable, launches it and restarts the app.',
        ],
      },
      {
        title: 'Performance and tests',
        items: [
          'The sequencer renders into a preallocated trigger buffer reused by the audio callback, removing per-tick allocation from the playback path.',
          '243 audio-crate unit tests cover metronome defaults, preview and seek, trigger-buffer reuse, installer URL validation and the bundled MP3 stream, and CI runs them with the mp3 feature enabled.',
        ],
      },
    ],
  },
  {
    version: '1.0.1',
    date: '2026-11-10',
    headline: 'Exporters, sample packs, input tools, a rebuilt tour and smoother timeline editing.',
    groups: [
      {
        title: 'Export and preview',
        items: [
          'Native WAV (16/24-bit) writing and a pure-Rust FLAC encoder, with MP3/OGG/M4A transcoding through ffmpeg when it is installed. Exports run on a blocking thread behind the desktop export command and its save dialog; Bounce keeps rendering WAV.',
          'Sample preview runs on its own stream: auditioning never interrupts playback and a second click replaces the first preview.',
        ],
      },
      {
        title: 'Packs and samples',
        items: [
          'Import a sample pack from a folder or a .zip. Samples are scanned recursively and tagged from their names and folders (kick, snare, hat, 808, bass and more).',
          'The pack index is stored as JSON and reloaded at launch, so imported packs survive a restart.',
          'Symphonia decodes wav, mp3, ogg, flac and m4a previews on every platform.',
        ],
      },
      {
        title: 'Input and tuning',
        items: [
          'A CPAL input stream with an optional monitor path, a mono take recorder that saves 16-bit WAV, and a tuner with note and cents display.',
          'Dev Mode in Settings → Audio reveals raw device strings, host APIs, channel counts and sample rates.',
        ],
      },
      {
        title: 'Startup, updates and feedback',
        items: [
          'A native splash window closes itself when the studio mounts, and the startup chime plays through the CPAL engine from a bundled WAV asset.',
          'Release checks parse tags, notes, assets and platform download links in Rust, and compare preview and production versions numerically.',
          'Help → Suggestions & Fixes posts a validated report with your OS and app version.',
        ],
      },
      {
        title: 'Timeline and editing',
        items: [
          'Edge auto-scroll while dragging: the playlist scrolls for clips, the loop bar and the playhead; the piano roll scrolls in both directions for note moves and resizes. The dragged item stays under the pointer and the edge glows.',
          'Drags commit once per animation frame, so items no longer lag behind the pointer.',
          'Visible grab and resize handles, loop and playhead readouts, and grabbing cursors for every drag.',
        ],
      },
      {
        title: 'Guided tour',
        items: [
          'The tour is rebuilt around the whole studio: transport, browser and packs, rack, steps, playlist, piano roll, mixer, bounce and files, audio and input, plugins, help and feedback — thirteen targeted stops.',
        ],
      },
      {
        title: 'Composition and DSP',
        items: [
          'Chord progression generator with pop, jazz, lo-fi, trap, house, cinematic and blues recipes.',
          'Velocity curve maths (linear, exponential, logarithmic, S-curve, compress), spectral freeze/blur and a seeded granular engine.',
        ],
      },
      {
        title: 'Builds and tests',
        items: [
          'Linux (.deb, RPM, AppImage), Windows (msi, nsis) and macOS (dmg) installers are built from the v1.0.1 tag.',
          '239 unit tests cover WAV/FLAC headers, decode round-trips, tuner pitch, progression diatonicism, velocity curves, spectral freeze, granular grains, release parsing, webhook payloads and pack scanning.',
        ],
      },
    ],
  },
  {
    version: '1.0.0',
    date: '2026-11-10',
    headline: 'The first public Synthra release: a native studio, DAW interchange, autosave and accessibility.',
    groups: [
      {
        title: 'Native audio engine',
        items: [
          'Desktop playback runs in Rust: CPAL output, a sample-accurate sequencer, 16 synth voices, a 3-band EQ, compressor and limiter on the master chain. Web Audio stays as the browser fallback.',
          'Transmitter transient/sustain split with hold and release, and a 60-second Audio Logger you can recover to WAV at any time.',
          'Chord detection and in-key chord suggestions, per-clip gain, pan, pitch, stretch and fades, custom note names and clip normalisation, all computed natively.',
          'VST3/CLAP hosting on Windows and macOS with out-of-process crash recovery; on Linux the plugin browser works and hosting is reported as unavailable.',
        ],
      },
      {
        title: 'Mixing, automation and editing',
        items: [
          'Mixer routing in Rust: free routing to any track, multiple sends, pre-fader sends, mute/solo and a sidechain ducker, with routing cycles refused.',
          'Automation lanes for any parameter: linear, hold, eased and S-curve segments, min/max re-ranging, looping and bipolar ranges.',
          'Piano-roll tools: strum, arpeggiate, flam, and twelve scales for highlighting and snapping.',
          'Playlist tools: slice, chop, quantize clip starts, trim, duplicate and consolidate.',
          'Modular effect graph: gain, low-pass, high-pass and drive nodes with summed fan-in and cycle rejection.',
        ],
      },
      {
        title: 'Studio',
        items: [
          'Channel rack with step sequencer, per-channel knobs, audition previews and live meters.',
          'Playlist with pattern clips, a piano roll with velocity lane, and a routing mixer with buses, sends and eight effects.',
          'Offline WAV bounce, mastering targets, Fix My Mix analysis with A/B, Hum to Melody and Inspire Me.',
          'Guided first-run tour and an in-app manual.',
        ],
      },
      {
        title: 'Projects',
        items: [
          'First launch opens a saved “Tutorial” project instead of a blank song.',
          'Projects dialog for opening old songs, starting a new one, saving the current song and deleting library entries.',
          'The last project is restored on launch; the Tutorial project cannot be deleted.',
        ],
      },
      {
        title: 'Desktop',
        items: [
          'Tauri 2 shell with Linux (.deb, RPM and AppImage), Windows (msi and nsis) and macOS (dmg) installers built by CI.',
          'Linux AppImage builds bundle GStreamer and the audio plugins; .deb and .rpm declare GStreamer plus a PulseAudio-compatible server. Windows installers embed WebView2 offline.',
          'Native window chrome, project/song/sample file dialogs and reveal-in-folder, with browser fallbacks.',
          'Animated startup splash with a short synthesized chime, switchable in Settings → Workflow.',
          'Update checks against GitHub Releases with a dismissible banner and Help → Check for updates; automatic launch checks can be switched off completely.',
          'Arch Linux openbeats-bin package: installs the 1.0.0 AppImage to /opt/openbeats with GTK, GStreamer and PulseAudio dependencies declared.',
          'Install guide covers Arch/AUR, AppImage, deb, RPM, Windows, macOS and source builds, plus a README FAQ.',
          'Plugin library with search, VST3/CLAP filters and vendor-style category filters, backed by a GitHub registry and bundled offline fallback; downloads open the publisher release.',
          'Synthra Gain proof plugin: Rust nice-plug source exporting VST3 and CLAP, with a Linux bundle and build script. Hosting inside Synthra remains future work.',
          'Community plugin submission template and registry validation scripts.',
        ],
      },
      {
        title: 'Interchange',
        items: [
          'Multi-track MIDI import/export (SMF type 1) for reference DAW, Ableton, Logic, Cubase, Studio One, Bitwig and REAPER.',
          'Ableton Live Set (.als) import from the gzipped XML, including tracks, clips, notes and tempo.',
          'REAPER (.rpp) import and export with tempo, tracks and MIDI items.',
          'Import / export song dialog with per-format fidelity notes and native binary save dialogs.',
        ],
      },
      {
        title: 'Sounds',
        items: [
          'Drag audio files anywhere into the studio to create sampler channels; multiple files import in one drop.',
          'Drop .mid, .als, .rpp or .obeats files to open them, with a visible drop target and clear feedback.',
          'One-shot import auto-tags tempo, brightness and instrument family, with a session sample bank.',
        ],
      },
      {
        title: 'Audio reliability',
        items: [
          'No more frozen green transport: audio must actually reach the running state before playback starts.',
          'WebKitGTK audio unlock uses a bounded resume plus a silent buffer, triggered by the first Spacebar or click.',
          'Linux packages now declare GStreamer base, good and PulseAudio plugins for Web Audio output.',
        ],
      },
      {
        title: 'Autosave',
        items: [
          'Crash-safe local snapshots with a selectable interval: 2, 5, 10, 15, 30 or 60 minutes, or Never.',
          'A final snapshot is written when the window closes, and the last snapshot restores automatically after a crash.',
          '“Save now” in Settings and the exact last-autosave time are always visible.',
        ],
      },
      {
        title: 'Accessibility',
        items: [
          'Screen-reader names and states for transport, workspace tabs, channel rows, steps, mixers and dialogs.',
          'Keyboard-operable knobs and faders with arrow, Page and Home/End control and spoken values.',
          'Reduce motion, reduce transparency, high contrast, visible focus rings, interface scale and density settings.',
          'ARIA live regions announce hints, saves and errors without trapping focus.',
        ],
      },
      {
        title: 'Performance',
        items: [
          'Dialogs, the command palette and the changelog are code-split, so the studio loads without their JavaScript.',
          'Workspace panels are memoised so theme and dialog changes do not rerender the rack, playlist or mixer.',
          'Playhead painting stays on requestAnimationFrame and is limited to step changes.',
        ],
      },
      {
        title: 'Interface fixes',
        items: [
          'Undo and redo are global, including when a select or dropdown has focus (Ctrl/Cmd+Z, Shift+Z, Y).',
          'Select and option text is explicitly colored against light and dark themes, with native color-scheme support.',
          'Discord Rich Presence now uses Synthra built-in application ID 1569568675198140446; reports “Making a beat..” and the project name, and can be switched off.',
        ],
      },
      {
        title: 'Interface',
        items: [
          'Classic and Modern interface modes over the same theme tokens.',
          'Eleven themes, including glass and liquid-glass variants in light and dark, plus Studio 2006.',
          'Colour editor with a wheel, HEX field and RGB inputs for every theme token, a glass toggle and JSON import/export.',
          'Command palette (Ctrl/Cmd+K) for transport, views, channels and project actions.',
        ],
      },
      {
        title: 'Workflow research',
        items: [
          'Project-wide key detection in the piano roll toolbar, estimated from all note pitch classes.',
          'Rounded playlist clip edges for clearer section boundaries, a recurring Ableton request.',
          'Audited reference DAW 2026 and Ableton Live 12 requests; dynamic mixer tracks, loop/chord generation, device A/B and project portability were already covered.',
        ],
      },
      {
        title: 'Design',
        items: [
          'Glass reworked against Apple Liquid Glass guidance: opaque content, frosted chrome, specular rims and a solid fallback.',
          'Docs compare glassmorphism with Liquid Glass and list the remaining fidelity gaps honestly.',
        ],
      },
      {
        title: 'Compatibility',
        items: [
          'Third-party VST3/AU hosting is not included in 1.0.0; the plugin library, Synthra Gain and file downloads ship, but loading plugins into the mixer remains future work.',
          'reference DAW .flp is a proprietary binary format, so reference DAW projects travel through MIDI rather than .flp.',
          'The Rust/CPAL audio migration is planned in docs/RUST_AUDIO.md; 1.0.0 still renders with Web Audio.',
        ],
      },
    ],
  },
];
