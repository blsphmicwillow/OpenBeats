# Master analyzer — design

Date: 2026-12-03. Status: decided by the builder under the owner's standing
instruction to keep adding DAW features.

## Intent

Mixing to a loudness target needs a live meter. OpenBeats had a peak meter
and an offline "Fix My Mix" report, but nothing you could watch while a song
plays.

## Behaviour

- A non-modal floating panel. It opens by clicking the master meter, from
  View → Master analyzer, or from the command palette.
- **Spectrum view:** 96 log-spaced bands from 20 Hz to 20 kHz. Bars fall by
  3 dB per tick, and a slower peak-hold line sits above them.
- **Stereo view:** a goniometer. Mid is drawn up and side across, so mono is a
  vertical line.
- **Readouts:**
  - Momentary (400 ms), short-term (3 s) and gated integrated loudness in LUFS
    (absolute gate −70 LUFS, relative gate −10 LU).
  - The integrated value's distance from the export mastering target, when one
    is set.
  - Held sample peaks for left and right. These are sample peaks; the panel
    does not claim true peak.
  - Phase correlation over the newest 100 ms.
- It measures only while the transport plays, every 100 ms (one BS.1770 block
  hop). **Reset** clears integrated loudness and the peak hold.

## Engines

- **Native:** the engine already keeps a 60 s ring of rendered master audio
  (`AudioLogger`). The `master_scope(seconds)` command returns the last 0.6 s
  as raw IPC bytes: an f32 sample rate, then interleaved stereo f32.
- **Web Audio:** a channel splitter and two 32768-point analysers tap the
  master gain. They are re-tapped when the graph is rebuilt.
- All maths is shared TypeScript (`src/audio/loudness.ts`). K-weighting uses
  the BS.1770 filters derived for any sample rate. Each block measures its last
  400 ms; the extra audio before that settles the filters.

## Testing

- **Unit tests:**
  - A −23 dBFS stereo 1 kHz sine reads −23 LUFS at 48 and 44.1 kHz.
  - Silence and quiet passages are gated out of the integrated value.
  - Short-term averaging and reset.
  - Peak, correlation, the spectrum band of a tone, and decoding the native
    payload.
- A Rust test of the payload layout.
- `npm run qa:analyzer`: plays the demo song and checks the live readouts,
  that both views draw, and that Reset and Close work.
