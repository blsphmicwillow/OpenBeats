# Sidechain ducking

## Goal

Make a strip dip while another strip plays, the kick-and-bass "pump", from the
mixer without routing tricks.

## Design

- `Strip.sidechain = { from, amount }` (src/model/sidechain.ts). It is
  repaired on load: a strip cannot key from itself or from a missing strip,
  and the amount is clamped to 0..1.
- Native (Rust): `MixerStrip` gains `sidechain_amount`. `MixerRuntime` builds
  a `Sidechain` ducker for each keyed strip, using the output sample rate
  from `ProjectGraph`. In `process` it ducks the strip's post-insert signal
  with the key strip's pre-fader signal: from this frame when the key was
  mixed first, otherwise from the previous frame (one sample late). The
  amount sets a -30 dB threshold, a ratio from 1:1 to 20:1, 3 ms attack and
  120 ms release. Before this, the snapshot always sent `sidechain: null` and
  the ducker was never connected.
- Web Audio: every strip has a `duck` gain before its fader. Web Audio has no
  sidechain input, so each note on the key strip's channels schedules a dip
  (`duckParam`): to 1 - 0.9 × amount in about 1 ms, held 40 ms, then released
  over about 120 ms. This runs live (`engine.triggerChannel`), in the song
  render (`renderSongToBuffer`) and in the strip-by-strip CLAP render
  (`connectFaderStage`).
- UI: "duck from" in the strip inspector, a Duck knob, and a ⇣ badge.

## Differences between the engines

The native ducker follows the key's level, so a long kick tail or an audio
clip on the key strip also ducks. The Web Audio ducker reacts only to notes.
For drum keys they sound alike.

## Tests

- sidechain.test.ts: amount mapping, repair, targets and candidates.
- mixer_runtime.rs: a keyed strip dips while the key plays, amount 0 is off,
  and a strip cannot duck itself.
- scripts/qa-sidechain.mjs: the UI sets the key, and an offline render with
  the kick at zero gain shows the pad dipping about 18 dB on each kick and
  steady without the sidechain.
