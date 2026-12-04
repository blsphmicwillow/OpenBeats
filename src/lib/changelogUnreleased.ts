// Generated from CHANGELOG.md by `npm run changelog:sync`. Do not edit by hand.

/** What this build carries beyond the last release, shown first in the Changelog tab. */
export const UNRELEASED_GROUPS: { title: string; items: string[] }[] = [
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
];
