# Roadmap

Ordered by impact, not by promise. Nothing here has a date.

## Next
- **Retire the Tauri app** — once the GPUI app (1.1.3) has had real-world use, it replaces the Tauri + React app and the web build is dropped. See [docs/GPUI_PORT.md](docs/GPUI_PORT.md).
- **Native Rust audio engine** — port the transport, instruments, mixer, effects and offline renderer to CPAL/Rust; keep the Web Audio implementation as the reference until null tests pass. See [docs/RUST_AUDIO.md](docs/RUST_AUDIO.md).
- **Turn on signed updates** — the auto-updater is built (every push to `main` publishes a signed feed; the app installs on launch and reopens). It goes live once the maintainers add the signing key: see [docs/RELEASING.md](docs/RELEASING.md#automatic-updates-signed-feed).
- **Model-based stem separation** — 1.1.1 ships on-device DSP separation (drums/bass/vocals/other); a small bundled source-separation model would separate dense acoustic mixes more cleanly.
- **WASM wavetable synth** — replace the oscillator engine with a wavetable oscillator behind the same `Instrument` interface, with user wavetable import.
## Done
- **Native GPUI desktop app** — the whole studio rebuilt in Rust on GPUI, with signed in-place updates (1.1.3).
- **Pan automation in the native engine and exports** (1.1.3).
- **Recording count-in** — one or two bars of metronome before a MIDI or audio take, cancelled by Play or Stop.
- **Session view (clip launcher)** — a scenes × tracks grid of pattern slots with bar-, beat- or 1/16-quantized launching, scene launch and per-track stop.
- **Mixer folders and strip freeze** — group strips under collapsible folders; freeze a channel-fed strip in Song mode so its instruments and inserts stop running while its fader, pan, mute, solo, sends, routing and automation stay live.

## Later
- Non-destructive per-clip effects and clip automation (1.1.1 has destructive clip processing with undo: stretch, pitch, noise reduction, spectral edits).
- Plugin delay compensation and a latency budget readout.
- Side-by-side project comparison (1.1.1 lists the changes between a snapshot and the current project).
- Dockable panels and a second window for the mixer.
- MIDI 2.0 input and MPE.
- ARA-style integration is **not** planned: it depends on closed host APIs.
- Native-speaker review of the translations (Spanish, French, German, Italian, Brazilian Portuguese, Dutch, Polish, Japanese, Simplified Chinese).

## Known gaps
- Installers are unsigned unless signing secrets are configured; macOS and Windows will warn.
- No cloud sync, accounts or telemetry. Projects are local JSON.
- Assistants are local heuristics, not generative models; they explain and correct, they do not compose full songs.

## How to help

Pick an item above, or a [good first issue](https://github.com/blsphmicwillow/Synthra/contribute). A hardware report for Windows or macOS audio, or for plugin routing, is as useful as a patch. See [CONTRIBUTING.md](CONTRIBUTING.md).
