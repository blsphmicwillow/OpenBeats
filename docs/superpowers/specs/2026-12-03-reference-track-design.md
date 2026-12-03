# Reference track A/B

## Goal

Compare a mix against a finished song without loudness fooling the ear:
flip between them in sync with the transport, at matched loudness.

## Design

- `integratedLoudness(left, right, sr)` (src/audio/loudness.ts) measures a
  whole file with BS.1770 K-weighting, 400 ms blocks every 100 ms and the
  usual -70 LUFS / -10 LU gates. It filters each channel once and uses prefix
  sums, so it is linear in the file length.
- src/model/reference.ts is pure: `matchGain` (mix LUFS minus reference LUFS,
  capped at ±24 dB, unity when either side is unknown or silent) and
  `referenceOffset` (the song position, wrapped into the reference length).
- src/audio/reference.ts plays the decoded reference in its own small
  AudioContext. That works next to both the Web Audio engine and the native
  CPAL engine.
- Store: `reference` (runtime only), `ui.referenceAB` and `ui.referenceMatch`.
  - `loadReference` decodes the file and measures it, then calls
    `measureMixLoudness`, which renders the song offline.
  - `watchReference` (subscribed once in App) silences the mix on B, through
    `engine.setMixMuted`, which `sync` and rebuilds respect, and through
    `set_master_gain` in the native engine. It reapplies the mute when
    playback starts, because the native snapshot carries the project master
    gain. It also starts the reference at the song position, restarts it when
    the playhead jumps back, and follows changes to the match gain.
- The UI is `ReferencePanel` inside the master analyzer.

## Limits

- The reference is not saved with the project.
- It plays on the default output device.
- The mix measurement uses the Web Audio offline renderer, so hosted CLAP
  inserts are not in it.

## Tests

- loudness.test.ts: whole-file loudness, silence and gating.
- reference.test.ts: matching gain, caps and offsets.
- scripts/qa-reference.mjs: load, both measurements, the matched gain, and
  B and A while playing.
