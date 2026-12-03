# Slicer — design

Date: 2026-12-03. Status: decided by the builder under the owner's standing
instruction to keep adding DAW features.

## Intent

Chopping a breakbeat or loop at its hits is a staple of beat-making. OpenBeats
could only split a clip at the playhead, one cut at a time.

## Decision: slices are Playlist clips

The native engine has no voice for sample channels: they fall back to a
synth there. Slices are therefore made as ordinary Playlist audio clips. That
way they play on both engines, and every clip tool (gain, fades, process,
quantize, copy) works on them. Mapping slices to keys in a sampler channel is
left for when native sample voices exist.

## Behaviour

- **Slice…** in the audio clip menu opens a dialog. It shows the clip's
  waveform with the cut points drawn live.
- **Transients** mode:
  - Energy-rise onset detection, with frames of 512 samples and a hop of 256.
  - A hit is a rise over the recent minimum that is loud enough compared with
    the loudest frame. Sensitivity lowers both bars.
  - Hits at least 50 ms apart. Each hit is refined to the first sample that
    reaches a quarter of the local peak.
- **Grid** mode cuts every 1/16, 1/8, 1/4, 1/2 or 1 bar from the clip start.
- **Snap slices to** 1/16, 1/8 or 1/4 moves each slice's start to the nearest
  grid line. Its source offset and length stay, so the audio is not stretched.
- One undo step replaces the clip with its slices in place.
- Reversed, looping or stretched clips are refused with a hint: process them
  first.

## Testing

- **Unit tests:**
  - Hits are found within 10 ms.
  - Sensitivity decides whether quiet hits are found.
  - The minimum gap is enforced, and silence yields nothing.
  - Mapping onsets into the clip window respects the slip offset.
  - Grid cuts.
  - Slices are contiguous and keep their source offsets.
  - Snapping keeps the audio.
- A store test: one undo step, and no-op cuts are ignored.
- `npm run qa:slicer`: a synthetic four-hit loop with one late hit is sliced
  through the real menu. The snapped slices land on beats 1–4, and Undo
  restores the clip.
