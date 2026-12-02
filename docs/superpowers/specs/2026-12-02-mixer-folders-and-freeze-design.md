# Mixer folders and strip freeze — design

Date: 2026-12-02. Status: approved by the owner.

## Intent

Big projects get heavy: many instruments with effect chains cost CPU, and a
long row of mixer strips with live meters costs drawing time (GPU). The owner
wants **CPU and GPU relief** without changing how the song sounds, plus a way to
organise the mixer.

- **Freeze**: render a mixer strip once to audio; while frozen it costs almost
  nothing and sounds the same. Unfreeze restores the live chain exactly.
- **Folders**: group strips under collapsible, named folders.

## Goals

1. Right-click a strip → **Freeze**. Everything feeding it (its channels'
   instruments and notes) and its insert chain are rendered to audio once.
2. While frozen, playback reads that audio instead of running those
   instruments and inserts, in **both** engines (desktop Rust/CPAL and browser
   Web Audio). The strip's fader, pan, mute/solo, sends, routing and volume
   automation stay live.
3. A frozen strip sounds the same as before freezing in the engine that plays
   it (desktop renders with the Rust engine; the browser with Web Audio).
4. **Unfreeze** restores the live chain with nothing lost. Freezing is one undo
   step; so is unfreezing.
5. If the user edits something a frozen strip depends on (notes, instrument,
   inserts, tempo, arrangement), the strip shows **"Out of date — refreeze"**.
   It keeps playing the frozen audio until the user chooses.
6. **Convert to audio**: copy a frozen strip's audio onto a Playlist track as
   an ordinary audio clip, to edit with the clip tools.
7. **Folders**: right-click a strip → Move to folder ▸ New folder… / existing
   folder / No folder. A folder header sits above its strips with name,
   colour, collapse toggle, folder mute and solo, and **Freeze folder**.
8. GPU relief: collapsed folders and frozen strips stop drawing live meters.

## Non-goals

- Freezing buses (strips fed only by other strips) or the master. v1 freezes
  strips that channels feed directly. Buses stay live and still process frozen
  strips' output and sends.
- Freezing in Pattern mode. Freeze renders the **song** (arrangement). In
  Pattern mode a frozen strip plays live, so pattern editing keeps working.
- Linux CLAP plugin inserts in the native freeze render (they render offline
  through their own path today); a strip with a CLAP insert can be frozen only
  if that offline path is used — see "Left to the builder".

## Anti-goals

- A freeze that audibly differs from the live strip in the same engine.
- Losing anything on unfreeze (notes, instruments, insert settings).
- A stale freeze that silently plays old audio with no sign it is stale.
- Folders that change routing or sound. Folders are organisation only, plus
  convenience mute/solo/freeze.

## Constraints found in the project

- Strips already have `group: string` and `collapsed: boolean`; saved layouts
  store `collapsedGroups` by group name. There is no UI to set `group`.
- Native: per-channel voice pools → per-channel insert processors →
  `MixerRuntime::process(channels)`, which sums each strip's inputs, applies
  the CLAP plugin, delay compensation, fader, sends and routing.
- Web Audio: channels connect to `engine.stripInput(stripId)`.
- Audio clips are decoded and cached natively (`render_audio_clips`) and in the
  browser (`sampleLibrary`), keyed by media SHA-256; the media store and
  `commitProcessedMedia` (from the clip-editing work) already turn rendered
  audio into stored, hashed media.
- Offline export renders with Web Audio only today; the desktop engine has no
  offline project render command.

## Approaches considered

- **A. Freeze on the mixer strip (chosen by the owner).** The rendered audio is
  a property of the strip; both engines play it straight into the strip's
  input. Mix stays identical, cleanly reversible.
- **B. Freeze as an audio clip on the Playlist.** Needs clip-to-strip routing
  in both engines and mixes frozen state into the arrangement, easy to break.

## Design

### Model (`.obeats`, backwards compatible)

```ts
Strip.group: string                 // existing; now the folder id ('' = none)
Strip.frozen?: {
  media_ref: MediaRef;              // 32-bit float WAV in the media store
  sample_id: string;
  engine: 'native' | 'web';         // which engine rendered it
  fingerprint: string;              // hash of everything the render depended on
  frozen_at: number;
} | null
Project.mixerFolders?: { id: string; name: string; color: string; collapsed: boolean }[]
```

`fingerprint` = SHA-256 of a canonical JSON of: tempo, swing, time signature,
song arrangement (clips) restricted to patterns that contain notes for the
strip's channels, those channels (preset, params, gain, pan, mute) and notes,
and the strip's insert chain. "Out of date" = fingerprint differs.

### Rendering a freeze

A derived project keeps only the channels feeding the strip, routes the strip
straight to an otherwise empty master at unity, removes its sends, fader
gain/pan and automation (those stay live), and renders the whole song plus a
tail (the longest insert decay, capped at 10 s). Output = the strip's signal
**after inserts, before the fader**.

- Desktop: a new Rust command `render_freeze(projectData, stripId)` runs the
  existing engine render loop offline (no device) and returns float PCM.
- Browser: the existing Web Audio offline renderer with the same derived
  project.

The result is stored with `commitProcessedMedia`.

### Playback

- Native: the playback snapshot carries, per strip, `frozen_media` (hash + ext).
  Channels feeding a frozen strip are skipped (no voices, no insert processing);
  the decoded frozen audio is added to that strip's input at the song position
  inside `MixerRuntime::process`. The strip's own CLAP insert is skipped too.
- Web Audio: channels feeding a frozen strip are not scheduled; a buffer source
  plays the frozen audio into `stripInput(stripId)` from the song position.
- Pattern mode: frozen strips play live (non-goal above).
- Offline export (bounce) uses the frozen audio too, so bounce = what you hear.

### Folders UI

A folder header in the strip row: colour chip, name (double-click to rename),
collapse ▸/▾, M, S, ❄ (freeze/unfreeze all in folder). Collapsed: its strips
shrink to the existing collapsed form with meters stopped. Folder mute/solo
set the strips' own mute/solo (no new audio concept). Deleting a folder moves
its strips to "No folder".

### Freeze UI

- Strip context menu: **Freeze** / **Unfreeze** / **Refreeze** (when out of
  date) / **Convert to audio**.
- A frozen strip shows ❄ and a tint; its insert slots are read-only with a
  note "Frozen — unfreeze to edit"; its channels in the Channel Rack show ❄
  and their note editing still works (it just marks the freeze out of date).
- Freezing shows progress in the hint bar and runs off the UI thread where the
  engine allows; one undo step.

### Testing

- Rust: a strip frozen from a rendered block equals the live strip output
  sample-for-sample (within 1e-5) over a test song; channels feeding a frozen
  strip trigger no voices; sends/fader of a frozen strip still apply.
- TS: fingerprint changes on note/instrument/insert/tempo edits and not on
  fader/pan/mute edits; derived freeze project keeps only the right channels;
  folder operations (move, rename, delete, collapse persist with layouts).
- Browser: freeze + unfreeze round trip restores the project exactly; frozen
  strip plays and a bounce includes it.

## Decided by the owner

- Approach A (freeze on the strip). Goal: CPU and GPU relief, same sound.
- Mixer folders alongside.

## My calls (owner can change)

- v1 freezes channel-fed strips only, not buses or master.
- Freeze covers Song mode; Pattern mode plays live.
- Stale freezes keep playing with an "Out of date" badge rather than
  auto-refreezing.
- Folders reuse the existing `group` field as the folder id.
- Freeze audio stored as 32-bit float WAV in the media store (like clip edits).

## Left to the builder

- Whether the native offline render can include a Linux CLAP insert through
  its existing offline path; if not, a strip with a CLAP insert offers freeze
  only in the browser renderer, with a note.
- Exact tail length rule and fingerprint canonicalisation details.
- How the native snapshot ships frozen media (reuse the playlist media cache).
