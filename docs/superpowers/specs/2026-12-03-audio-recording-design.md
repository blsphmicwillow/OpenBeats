# Audio recording into the Playlist — design

Date: 2026-12-03. Status: decided by the builder under the owner's standing
instruction to keep adding DAW features.

## Intent

Every DAW records a microphone or instrument onto the timeline. OpenBeats
could already capture a native take in **Settings → Audio**, but it saved the
take to a file. Nothing put the take on the Playlist.

## Behaviour

- A 🎙 **audio arm** button sits next to Record arm. A take runs while
  **Record**, the audio arm and the transport are all on. It ends when any of
  them turns off.
- On stop, the take is imported like a dropped sample:
  - It is hashed into the media store, peaks are built off the main thread,
    and it becomes one audio clip and one undo step.
  - It starts at the tick where recording began.
  - It goes on the first track with no pattern or audio clip over the take's
    span. If every track is busy, a new track is added.
- **Desktop:** the existing CPAL input stream (`start_input` /
  `start_input_recording`) records. The new `take_input_recording` command
  ends the take and returns 16-bit WAV bytes over raw IPC.
- **Browser:** `getUserMedia` with echo cancellation, noise suppression and
  auto-gain off, recorded by `MediaRecorder`.

## Non-goals

- Latency compensation.
- Punch in/out ranges.
- Loop-record comps.
- Multi-input or multi-track recording.
- Input monitoring changes (that stays in Settings → Audio).

## Testing

- `freeRecordingTrack` unit tests (`src/model/recordTake.test.ts`).
- Start/stop edge tests (`src/store.audioTake.test.ts`).
- A Rust test that the take bytes parse as WAV.
- `npm run qa:audiotake`: Chromium's fake microphone records a real take in
  Song mode and checks its position, name and track.
