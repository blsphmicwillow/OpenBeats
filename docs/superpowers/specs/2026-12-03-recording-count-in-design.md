# Recording count-in

## Goal

Come in on the downbeat: one or two bars of metronome before a MIDI or audio
take starts, without leaving the transport.

## Design

- `src/model/countIn.ts` is pure.
  - `COUNT_IN_OPTIONS` is 0, 1 or 2 bars; `normalizeCountIn` repairs a stored
    value.
  - `countInClicks(bars, bpm)` returns every beat's time in seconds, with the
    first beat of each bar accented and the beats left for the badge.
  - `countInSeconds(bars, bpm)` gives the total length.
  - `wantsCountIn(bars, transport)` runs a count-in only when a recording is
    armed, playback is stopped and session mode is off.
- `Settings.countInBars` is saved with the settings and defaults to 0.
  `transport.countIn` holds the beats left while a count-in runs, or null.
- In `src/store.ts`, `play()` calls `startCountIn` when `wantsCountIn` says
  so. `startCountIn` schedules each click with its own timer (a small lead
  before the beat), updates the badge, then calls `play()` with `skipCountIn`
  set so the count-in is not started again.
  - Cancelling clears every timer, so clicks that have not sounded yet never
    play. `togglePlay` and `stop` cancel, and the first Play press during a
    count-in acts as a cancel.
  - Web Audio clicks use the engine's sample-timed `click`; the desktop build
    sends `nativePlayMetronome` on the same timers.
- Settings → Audio → MIDI gains a **Recording count-in** select (Off, 1 bar,
  2 bars). The top bar shows the countdown beside Play.

## Tests

- `src/model/countIn.test.ts`: a click on every beat with accented downbeats,
  the gate for armed and stopped, and repairing a bad setting.
- `src/store.countin.test.ts`: one bar counts down and then starts playback;
  Play during the count-in cancels it; nothing counts in when the setting is
  off or nothing is armed.
- `scripts/qa-countin.mjs`: the real UI shows 4, 3, 2, 1, starts playback near
  the expected time, and a Play press during the count-in cancels it.
