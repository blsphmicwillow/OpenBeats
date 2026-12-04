import type { SidechainSetting } from './sidechain';
import type { MidiLink, MidiTarget } from './midiLearn';
import type { SessionGrid } from './session';
/**
 * OpenBeats — core data model.
 *
 * The project follows FL Studio's mental model:
 *   channels  -> the instruments in the Channel Rack
 *   patterns  -> per-channel notes; the Channel Rack's step grid is a view of them
 *   playlist  -> tracks holding clips that reference patterns
 *   strips    -> the mixer, with free routing to buses and the master
 */

import type { AudioClip, MediaRef } from './audioClip';
import type { LanguageCode } from '../i18n/languages';

export type PresetId =
  | 'kick'
  | 'snare'
  | 'hat'
  | 'openhat'
  | 'clap'
  | 'tom'
  | 'rim'
  | 'bass'
  | 'sub'
  | 'fmbass'
  | 'lead'
  | 'keys'
  | 'glass'
  | 'choir'
  | 'chords'
  | 'pluck'
  | 'pad'
  | 'fx'
  | 'sample'
  /** Physical-model drum shell (Anvil). */
  | 'anvil'
  /** Additive spectral synth (Prism). */
  | 'prism'
  /** Three-saw analog poly (Sundial). */
  | 'sundial'
  /** Karplus-Strong plucked string (Cordwood). */
  | 'cordwood'
  /** Two-operator FM hybrid (Vector Nine). */
  | 'vector9'
  /** Resonant mono acid bass (Acid Well). */
  | 'acidwell'
  /** Generative patch (Dice). */
  | 'dice'
  /** Granular cloud (Dust Devil). */
  | 'dustdevil'
  /** Formant vocal synth (Chatter). */
  | 'chatter'
  /** Felted physical piano (Hammer Felt). */
  | 'hammerfelt';

export type EffectType =
  | 'eq3'
  | 'eq10'
  | 'comp'
  | 'limiter'
  | 'reverb'
  | 'delay'
  | 'drive'
  | 'filter'
  | 'chorus'
  | 'phaser'
  | 'bitcrush'
  | 'tremolo'
  | 'autopan'
  | 'ringmod';

export interface Note {
  id: string;
  /** MIDI note number. */
  pitch: number;
  /** Start position in 16th-note steps. */
  start: number;
  /** Length in steps. */
  len: number;
  /** 0..1 */
  vel: number;
  /** Chance the note plays on a given loop, 0..1 (default 1). Seeded, so every playback and export agree. */
  chance?: number;
  /** Ratchet: the note retriggers this many times inside its length (1..8, default 1). */
  ratchet?: number;
  /** Trig condition: plays only on loop `n` of every `of` loops (1:2, 2:4, 4:4 …). */
  cond?: { n: number; of: number };
}

export interface Channel {
  id: string;
  name: string;
  color: string;
  preset: PresetId;
  /** Mixer strip this channel feeds. */
  mixer: number;
  /** 0..1.25 */
  gain: number;
  /** -1..1 */
  pan: number;
  mute: boolean;
  solo: boolean;
  /** MIDI note the step sequencer writes, and the sample root for `sample` channels. */
  root: number;
  /** 0..1 — brightness / filter opening. */
  tone: number;
  /** 0..1 — envelope decay. */
  decay: number;
  /** 0..1 — envelope attack. */
  attack: number;
  /** 0..1 — envelope release. */
  release: number;
  /** Step length in steps for step-sequencer notes. */
  stepLen: number;
  /** Loaded one-shot sample (session only; see README). */
  sample?: {
    id: string;
    name: string;
    root: number;
    /** Auto-tagger output. */
    tags?: string[];
    bpm?: number | null;
    brightness?: number;
    kind?: string;
  };
  /** "Unload instrument" — keeps the channel but stops it using CPU/RAM. */
  unloaded?: boolean;
  /** Note offset in semitones, for the one-click transpose feature. */
  transpose?: number;
}

export interface Pattern {
  id: string;
  name: string;
  color: string;
  /** Length in bars (4/4). */
  bars: number;
  /** channelId -> notes */
  notes: Record<string, Note[]>;
}

export interface Track {
  id: string;
  name: string;
  color: string;
  mute: boolean;
  solo: boolean;
  height: number;
  /** Playlist folder id, when the track sits in one. */
  folder?: string;
}

/** A Playlist folder: a named, collapsible group of adjacent tracks. */
export interface TrackFolder {
  id: string;
  name: string;
  color: string;
  collapsed: boolean;
}

export interface Marker {
  id: string;
  name: string;
  /** Position on the song timeline in 16th steps. */
  start: number;
}

export interface Clip {
  id: string;
  pattern: string;
  track: number;
  /** Start in steps. */
  start: number;
  /** Length in steps. */
  len: number;
  /**
   * Clip gain envelope value, 1 = unity. Multiplies the clip's velocity in both
   * the Web Audio path and the native Rust sequencer.
   */
  gain?: number;
  /** Per-clip pan, -1 (left) .. 1 (right). Applied by the native engine. */
  pan?: number;
  /** Per-clip transpose in semitones. */
  pitch?: number;
  /** Time multiplier: 2 plays the pattern twice as long (half speed). */
  stretch?: number;
  /** Fade lengths in steps. */
  fadeIn?: number;
  fadeOut?: number;
}

export interface Effect {
  id: string;
  type: EffectType;
  bypass: boolean;
  params: Record<string, number>;
}

export interface Send {
  to: number;
  amount: number;
}

export interface ClapPluginInsert {
  id: string;
  name: string;
  vendor: string;
  /** Opaque CLAP state bytes captured by the native host. */
  state?: number[] | null;
  /** Current writable parameter values, keyed by their stable CLAP IDs. */
  parameters?: Record<number, number>;
}

export type AutomationTarget = 'volume' | 'pan';
export type AutomationCurve = 'linear' | 'hold' | 'smooth';

export interface AutomationPoint {
  id: string;
  /** Arrangement position in 16th steps. */
  step: number;
  /** Volume 0..1.25, pan -1..1. */
  value: number;
  /** Shape of the segment from this point to the next point. */
  curve?: AutomationCurve;
}

export interface AutomationLane {
  target: AutomationTarget;
  points: AutomationPoint[];
}

export interface Strip {
  id: number;
  name: string;
  color: string;
  gain: number;
  pan: number;
  mute: boolean;
  solo: boolean;
  /** Where this strip's output goes. 0 = master. */
  route: number;
  sends: Send[];
  effects: Effect[];
  /** Linux CLAP effect hosted out of process on this channel strip. */
  clapPlugin?: ClapPluginInsert | null;
  /** Optional group label used by the mixer's collapse feature. */
  group: string;
  collapsed: boolean;
  /** Web Audio-only strip automation. Native CPAL does not apply these lanes. */
  automation: AutomationLane[];
  /** Rendered audio standing in for this strip's channels and inserts (Song mode). */
  frozen?: StripFreeze | null;
  /** Sidechain ducking: this strip dips while the `from` strip plays. */
  sidechain?: SidechainSetting | null;
}

/** A strip rendered to audio: post-insert, pre-fader, from song step 0. */
export interface StripFreeze {
  /** 32-bit float WAV in the media store. */
  media_ref: MediaRef;
  sample_id: string;
  /** Which engine rendered it; playing it in the other engine marks it out of date. */
  engine: 'native' | 'web';
  /** `freezeFingerprint` of the project the freeze was rendered from. */
  fingerprint: string;
  frozen_at: number;
}

/** A mixer folder. Strips join one by setting `Strip.group` to its id. */
export interface MixerFolder {
  id: string;
  name: string;
  color: string;
  collapsed: boolean;
}

/** One 16th of a groove: how far it leans off the grid, and how hard it hits. */
export interface GrooveSlot {
  /** Steps off the grid, -0.5..0.5 (negative = early). */
  offset: number;
  /** Velocity scale, 0.1..1.5 (1 = unchanged). */
  vel: number;
}

export interface Groove {
  id: string;
  name: string;
  /** One slot per step; length 16 (one bar) or 32 (two bars). */
  slots: GrooveSlot[];
}

export interface Project {
  version: 1;
  name: string;
  bpm: number;
  /** 0..1 — delays odd 16ths. */
  swing: number;
  /** Seed for step chance; change it to re-roll every chance step at once (default 0). */
  seed?: number;
  /** Grooves extracted by the user (timing and accent per 16th of a bar). */
  grooves?: Groove[];
  beatsPerBar: number;
  beatUnit: number;
  channels: Channel[];
  patterns: Pattern[];
  tracks: Track[];
  clips: Clip[];
  /** Arrangement landmarks. Missing on old projects and normalized to []. */
  markers: Marker[];
  /**
   * Playlist audio clips. Web Audio only in 1.0.5 — the native Rust sequencer
   * has pattern clips but no audio-clip voice. Projects saved before 1.0.5 have
   * no such key and load with an empty list.
   */
  audioClips: AudioClip[];
  /** Session view clip-launcher grid; missing on projects saved before it existed. */
  session?: SessionGrid;
  /** MIDI learn: hardware controller links to mixer and channel controls. */
  midiLinks?: MidiLink[];
  strips: Strip[];
  /** Mixer folders; missing on projects saved before 1.1.2. */
  mixerFolders?: MixerFolder[];
  /** Playlist track folders; members set `Track.folder`. */
  trackFolders?: TrackFolder[];
  currentPattern: string;
  masterGain: number;
  metronome: boolean;
  loop: boolean;
  loopStart: number;
  loopEnd: number;
  /** Index of the mixer strip currently in focus. */
  selectedStrip: number;
  selectedChannel: string | null;
  updatedAt: number;
}

export interface Theme {
  id: string;
  name: string;
  bg: string;
  panel: string;
  panel2: string;
  panel3: string;
  border: string;
  text: string;
  dim: string;
  accent: string;
  accentText: string;
  playhead: string;
  selection: string;
  channelColors: string[];
  dark: boolean;
  /** Enables translucent panels and backdrop blur (Glass / Liquid Glass). */
  glass?: boolean;
}

export type KeyAction =
  | 'playToggle'
  | 'record'
  | 'songMode'
  | 'playlist'
  | 'pianoRoll'
  | 'mixer'
  | 'browser'
  | 'settings'
  | 'save'
  | 'undo'
  | 'redo'
  | 'duplicate'
  | 'nextPattern'
  | 'prevPattern'
  | 'metronome'
  | 'addMarker'
  | 'prevMarker'
  | 'nextMarker'
  | 'help';

export type UiMode = 'classic' | 'modern';
export type MasterTarget = 'none' | 'spotify' | 'club' | 'soundcloud' | 'youtube';

/** A saved insert chain, reusable on any mixer strip. */
export interface FxChainTemplate {
  id: string;
  name: string;
  effects: Effect[];
}

/** A named workspace: panel sizes, visibility, active view and collapsed groups. */
export interface WorkspaceLayout {
  id: string;
  name: string;
  rackWidth: number;
  browserWidth: number;
  lowerHeight: number;
  browserOpen: boolean;
  tab: WorkspaceTab;
  /** Mixer group labels whose strips were collapsed when the layout was saved. */
  collapsedGroups: string[];
}

/** MIDI keyboard input. */
export interface MidiPreferences {
  enabled: boolean;
  /** Port name, or '' for every connected input. */
  device: string;
  /** Snap recorded note starts and lengths to the piano roll grid. */
  snapRecording: boolean;
}

export interface AudioPreferences {
  /** Host-qualified output id, including synthetic PipeWire/Pulse sink ids. */
  outputId: string | null;
  /** Display name for the selected output, retained while it is unplugged. */
  outputLabel: string | null;
  /** Host-qualified input id used by monitoring and one-take recording. */
  inputId: string | null;
  /** Reopen the output with the device minimum buffer. */
  lowLatency: boolean;
  /** Cue bus level on outputs 3/4. */
  cueGain: number;
  /** Input monitoring level. */
  monitorGain: number;
}

export interface Settings {
  /** UI language. Strings not yet translated fall back to English. */
  language: LanguageCode;
  themeId: string;
  /** Classic FL-style chrome or the modernised vector skin. Themes apply to both. */
  uiMode: UiMode;
  /** Bounce target for the mastering chain. */
  masterTarget: MasterTarget;
  /** GitHub repo (owner/name) used for update checks. */
  updateRepo: string;
  autoCheckUpdates: boolean;
  /** Version the user dismissed, so the banner does not return. */
  dismissedUpdate: string | null;
  /** Install signed updates automatically on launch (desktop). */
  autoInstallUpdates: boolean;
  /** When the last update check completed, in epoch milliseconds. */
  lastUpdateCheck: number | null;
  changelogSeen: string;
  customTheme: Theme;
  /** Overrides the theme accent when set. */
  accent: string | null;
  /** UI scale 0.8 .. 1.3 */
  scale: number;
  density: 'comfortable' | 'compact';
  showHints: boolean;
  /** Show parameter values next to the pointer, not only in the hint bar. */
  cursorHints: boolean;
  /** Grid snap in steps: 1 = 1/16, 0.25 = 1/64, 0 = off */
  snap: number;
  autoScroll: boolean;
  showMeters: boolean;
  /** Short synthesized sound when the app opens. */
  startupChime: boolean;
  /** Native output/input choice and per-device levels. */
  audio: AudioPreferences;
  midi: MidiPreferences;
  /** Bars of metronome before a recording starts: 0 (off), 1 or 2. */
  countInBars: 0 | 1 | 2;
  reduceMotion: boolean;
  /** Stronger borders and text for low-vision use. */
  highContrast: boolean;
  /** Always draw a visible keyboard focus ring. */
  focusRings: boolean;
  /** Replace translucent glass with opaque panels and disable blur. */
  reduceTransparency: boolean;
  /** Minutes between autosaves; 0 disables timed autosave. */
  autosaveMinutes: 0 | 2 | 5 | 10 | 15 | 30 | 60;
  /** Discord Rich Presence, including the "Making a beat.." activity. */
  discordRpc: boolean;
  keymap: Record<KeyAction, string>;
  tutorialDone: boolean;
  sweepDemo: boolean;
  /** Saved insert chains, usable on any mixer strip. */
  fxChains: FxChainTemplate[];
  /** Named panel layouts. */
  layouts: WorkspaceLayout[];
}

export type WorkspaceTab = 'playlist' | 'pianoroll' | 'mixer' | 'session' | 'changelog' | 'history';

export interface SavedProject {
  id: string;
  name: string;
  updatedAt: number;
  project: Project;
}

export interface UpdateAsset {
  name: string;
  url: string;
  size?: number;
  recommended?: boolean;
}

export interface UpdateInfo {
  version: string;
  notes: string;
  url: string;
  publishedAt?: string;
  repo: string;
  /** Every installer on the release, so the native updater can pick one. */
  assets?: UpdateAsset[];
  /** Direct installer for this platform, when the release has one. */
  downloadUrl?: string;
}

export interface UIState {
  tab: WorkspaceTab;
  /** Id of the saved workspace layout currently in effect, if any. */
  activeLayout: string | null;
  browserOpen: boolean;
  rackWidth: number;
  browserWidth: number;
  lowerHeight: number;
  hint: string;
  contextMenu: { x: number; y: number; items: MenuItem[] } | null;
  settingsOpen: boolean;
  aboutOpen: boolean;
  learnOpen: boolean;
  tutorialStep: number | null;
  paletteOpen: boolean;
  fixMixOpen: boolean;
  /** The floating master analyzer (spectrum, stereo, loudness). */
  analyzerOpen: boolean;
  humOpen: boolean;
  inspireOpen: boolean;
  /** Id of the audio clip whose destructive edit is running, if any. */
  clipProcessing: string | null;
  /** Mixer strip whose freeze render is running, if any. */
  freezing: number | null;
  /** Audio clip whose Process audio dialog is open, if any. */
  clipProcessOpen: string | null;
  /** Audio clip open in the spectral editor, if any. */
  spectralOpen: string | null;
  /** Audio clip id open in the Slicer. */
  slicerOpen: string | null;
  /** Process preselected when the dialog opens (e.g. from “Separate stems…”). */
  clipProcessKind: 'stretch' | 'pitch' | 'denoise' | 'amplify' | 'invert' | 'dc' | 'stems' | null;
  exchangeOpen: boolean;
  exportOpen: boolean;
  projectHubOpen: boolean;
  pluginsOpen: boolean;
  update: UpdateInfo | null;
  updateChecking: boolean;
  /** Signed automatic update progress (desktop). */
  autoUpdate: import('../lib/autoUpdate').AutoUpdateState;
  exporting: null | { progress: number };
  /** The control waiting for a MIDI controller move, if MIDI learn is on. */
  midiLearn: MidiTarget | null;
  /** Shows the velocity graph under the selected channel's steps. */
  stepGraph: boolean;
  /** Reference A/B: which side you hear. */
  referenceAB: 'mix' | 'ref';
  /** Play the reference at the mix's loudness. */
  referenceMatch: boolean;
  toast: string | null;
}

export interface MenuItem {
  label?: string;
  shortcut?: string;
  onClick?: () => void;
  checked?: boolean;
  danger?: boolean;
  separator?: boolean;
  disabled?: boolean;
  submenu?: MenuItem[];
}

export interface TransportSnapshot {
  playing: boolean;
  songMode: boolean;
  step: number;
  bar: number;
  beat: number;
  startedAt: number;
}

/** A reference song loaded for A/B (runtime only). */
export interface ReferenceTrack {
  name: string;
  /** Integrated loudness of the reference, LUFS. */
  lufs: number;
  duration: number;
  /** Integrated loudness of the mix, or null before it is measured or when silent. */
  mixLufs: number | null;
  measuring: boolean;
}
