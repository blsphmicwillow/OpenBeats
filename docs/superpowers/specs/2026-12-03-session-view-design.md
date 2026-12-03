# Session view (clip launcher) — design

Date: 2026-12-03. Status: decided by the builder under the owner's standing
instruction to keep adding DAW features.

## Intent

Performance-oriented DAWs let you jam by launching loops in a grid of slots
and scenes, instead of arranging on a timeline. OpenBeats only had the Playlist.

## Behaviour

- A **Session** workspace tab. Columns are the Playlist tracks; rows are scenes
  (4 by default, "+ Scene" adds one, up to 64).
- **Slots:**
  - Clicking an empty slot, or right-clicking any slot, opens a menu of the
    project's patterns. A filled slot also offers "Edit in Piano roll" and
    "Clear slot".
  - Assigning a slot is one undo step and is saved with the project
    (`project.session`). Older projects load an empty grid.
- **Launching:**
  - Clicking a filled slot launches it. While the session plays, the launch is
    queued and starts on the next boundary (launch quantize: 1 bar, a beat or
    1/16, saved with the grid).
  - Each track plays one slot at a time, looped from the global step where it
    started.
  - **▶ scene** queues a whole row; an empty slot in that row stops its track.
    ■ under a column stops that track, and **Stop all clips** stops every
    track, each on the boundary.
- Launching while stopped starts session playback at once. Transport **Stop**
  ends session mode and clears what was playing.

## Engines

The native engine plays a snapshot taken when playback starts and has no live
edits. Launches change what plays mid-run, so session playback uses the Web
Audio scheduler on every platform. On the desktop, Web Audio is created on
demand for this (and for automation playback, which has the same need).
Queued launches are applied inside the scheduler's look-ahead, on the exact
step where they start.

## Testing

- **Model unit tests:**
  - Normalization of missing and ragged data.
  - Slot growth.
  - Quantized launches, with one slot per track.
  - Scene launch and stop.
  - Per-slot looping from its own start.
- **Store tests:**
  - Assignment is one undo step.
  - Starting while stopped is immediate; launching while playing is queued.
  - Stop resets session mode.
- `npm run qa:session`:
  - Slots are filled through the real menu.
  - A scene launch reaches the master bus.
  - A queued launch starts exactly on a bar line.
  - Stop all clips works.
