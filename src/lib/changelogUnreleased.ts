// Generated from CHANGELOG.md by `npm run changelog:sync`. Do not edit by hand.

/** What this build carries beyond the last release, shown first in the Changelog tab. */
export const UNRELEASED_GROUPS: { title: string; items: string[] }[] = [
  {
    title: "Fixed",
    items: [
      "The top bar fits the window again. Between 1024 and 1919 px wide it ran wider than the screen, so Bounce, Plugins, Settings and Help scrolled out of reach (at 1440 px the bar needed about 1710 px). It now sheds the GPL chip, the logo wordmark, the Bounce and Plugins labels (their icons stay), the time signature and undo/redo, in that order, as the window narrows.",
      "Stem export keeps sidechain ducking. Each stem used to derive its ducks from its own muted copy of the song, where the key strip is silent, so a ducked stem lost the pump and no longer summed to the mix. The schedule now comes from the whole song, and a frozen key strip leaves stems un-ducked exactly as it leaves the mix. Soloing a channel no longer removes the pump either, since stems ignore solos.",
      "Song export now honours each mixer strip's fader, pan, mute and solo. Before this, the offline render (browser WAV export, and desktop export of projects without CLAP inserts) started every strip at unity, centred and unmuted. Only automated faders and pans were applied.",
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
      "OpenBeats remembers the last few minutes of notes you play while not recording; the badge shows how many. A pause with no keys held starts a new phrase, and Capture keeps only the newest one.",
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
  {
    title: "Languages",
    items: [
      "Four new interface languages: **Português (Portugal)**, **Русский**, **Türkçe** and **한국어**, for fourteen in all. Every string in the app, including the new tour, is translated, and the coverage test now guards all thirteen translations.",
    ],
  },
  {
    title: "Tutorial",
    items: [
      "The guided tour is rewritten for today's OpenBeats: 16 steps now cover recording and count-in, the step graph, piano roll tools and chord stamps, audio-clip slicing and stem separation, the Session view, sidechain ducking and folders, MIDI keyboards and MIDI learn, the master analyzer and reference track, stem export and automatic updates.",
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
      "OpenBeats updates itself: on launch it downloads the newest build in the background, checks its signature, installs it and reopens, on Windows, macOS (Apple silicon and Intel) and Linux. It never restarts while you are working; a **Restart now** banner appears instead and the update installs when you quit.",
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
];
