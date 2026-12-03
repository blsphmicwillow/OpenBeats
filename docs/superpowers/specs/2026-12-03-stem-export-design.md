# Stem export

## Goal

Hand a mix to another DAW or a mix engineer: one WAV per mixer insert, all
the same length, starting at bar 1.

## Design

- `stemProjects(project)` (src/model/stemExport.ts) is pure. For each strip
  that has channels routed to it, it clones the project and mutes every
  channel on other strips, clears all solos, unmutes the target strip, drops
  other strips' freezes (a freeze would otherwise play despite the channel
  mutes), clears the master inserts and removes audio clips. A last plan keeps
  only the audio clips, which route to master directly.
- Sends, routing to buses and the master fader stay, so a stem includes its
  bus processing and the stems sum to the pre-master mix.
- `renderStemsZip` (src/audio/stemRender.ts) renders each plan with the normal
  offline renderer (CLAP inserts too on the desktop), pads them to the longest
  render and writes 32-bit float WAVs into a stored (uncompressed) ZIP from
  src/lib/zipStore.ts. WAV barely compresses, so no deflate.
- The browser downloads `<song>-stems.zip`. The desktop app uses the native
  save dialog; `save_binary_file` now picks its filter by the suggested
  extension.

## Tests

- zipStore: CRC-32 vectors and header layout.
- stemExport: which channels each stem keeps, solos, freezes, the audio stem.
- scripts/qa-stems.mjs: exports in the real UI and checks the ZIP holds one
  equal-length WAV per used insert.
