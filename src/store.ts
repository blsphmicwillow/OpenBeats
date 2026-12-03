import { create } from 'zustand';
import type {
  Channel,
  Clip,
  EffectType,
  KeyAction,
  AutomationPoint,
  AutomationTarget,
  Groove,
  Marker,
  MenuItem,
  Note,
  Pattern,
  PresetId,
  Project,
  SavedProject,
  Settings,
  Strip,
  UIState,
  ReferenceTrack,
} from './model/types';
import {
  blankProject,
  createChannel,
  createEffect,
  createPattern,
  createStrip,
  DEFAULT_KEYMAP,
  defaultSettings,
  demoProject,
  note as makeNote,
  stepsPerBar,
  uid,
} from './model/defaults';
import { engine, routeIsSafe } from './audio/engine';
import { SAMPLE_BANK } from './audio/instruments';
import { advanceAudioClips, startAudioClips, stopAudioClips } from './audio/audioClipTransport';
import { advanceFrozen, stopFrozen } from './audio/frozenTransport';
import {
  activeFrozenStrips,
  freezeBlocker,
  freezeFingerprint,
  freezeTailSeconds,
  frozenChannelIds,
} from './model/freeze';
import { createAudioClipFromDrop, normalizeAudioClips, secondsToTicks, ticksToSeconds, TICKS_PER_STEP, type AudioClip } from './model/audioClip';
import { freeRecordingTrack } from './model/recordTake';
import { quantizeSlices, sliceAudioClip } from './model/slicer';
import {
  advanceSession,
  applyFollowActions,
  captureChanges,
  captureToClips,
  closeCapture,
  setFollow,
  type CaptureSpan,
  type FollowAction,
  emptyLive,
  eventsAtSessionStep,
  normalizeSession,
  queueScene,
  queueSlot,
  queueStop,
  queueStopAll,
  setSlot,
  type SessionLive,
} from './model/session';
import { splitAudioClip, splitPatternClip } from './model/clipSplit';
import {
  pasteAudioClip,
  pastePatternClip,
  snapshotClip,
  type ClipClipboard,
} from './model/clipClipboard';
import { markerLoopRange, nextMarker, normalizeMarkers, previousMarker } from './model/markers';
import { normalizeAutomation, projectHasAutomation } from './model/automation';
import { removeTrackAt } from './model/tracks';
import { normalizeTrackFolders, regroupTracks } from './model/trackFolders';
import { applyGroove, grooveFromOnsets, normalizeGrooves } from './model/groove';
import { detectTransients } from './model/slicer';
import { getSample, putSample, verifySample } from './audio/mediaStore';
import { BUNDLE_EXTENSION, buildBundle, matchRelinks, openBundle } from './lib/projectBundle';
import { captureNotes, MidiCaptureBuffer, type CaptureEvent } from './model/midiCapture';
import { isZip } from './lib/zipRead';
import { buildPeaksOffThread } from './audio/waveformClient';
import { getSampleBuffer, registerSample } from './audio/sampleLibrary';
import { encodeFloatWav, type ClipAudio, type ClipProcess } from './audio/clipDsp';
import { processClipOffThread, separateStemsOffThread } from './audio/clipDspClient';
import { STEM_NAMES, type StemName } from './audio/stems';
import type { MediaRef } from './model/audioClip';
import { processLabel, processedClipPatch, processedName } from './audio/clipEdit';
import { analyzeSample } from './lib/tagging';
import {
  eventsAtPatternStep,
  eventsAtSongStep,
  isChannelAudible,
  patternSteps,
  songLengthSteps,
  stepsToSeconds,
  swingOffset,
} from './audio/sequencer';
import {
  downloadBlob,
  renderSongToBuffer,
  renderSongToBufferWithPlugins,
  renderStripPreFader,
  renderSongToWav,
  renderSongToWavWithPlugins,
} from './audio/export';
import { renderStemsZip } from './audio/stemRender';
import { setStepVelocities as applyStepVelocities } from './model/stepGraph';
import { matchGain, referenceOffset } from './model/reference';
import { normalizeSidechain } from './model/sidechain';
import { countInClicks, countInSeconds, normalizeCountIn, wantsCountIn } from './model/countIn';
import { integratedLoudness } from './audio/loudness';
import {
  decodeReference,
  playReference,
  referencePlaying,
  setReferenceBuffer,
  setReferenceGain,
  stopReference,
} from './audio/reference';
import { ccToValue, learnLink, linkLabel, linksForCc, normalizeMidiLinks, unlinkTarget, type MidiTarget } from './model/midiLearn';
import { masterBuffer, type MasterTarget } from './lib/mastering';
import {
  captureNativePluginStates,
  nativeCachePlaylistMedia,
  nativeExportAudio,
  nativeHasPlaylistMedia,
  playlistMediaExtension,
  processNativeClapOffline,
  setNativeMasterGain,
  nativePlayMetronome,
} from './lib/nativeAudio';
import { exportFormat, type ExportFormatId } from './lib/exportFormats';
import { checkForUpdate } from './lib/updates';
import {
  canStartInstall,
  runLaunchUpdate,
  type AvailableUpdate,
  type AutoUpdateState,
  type UpdaterStatus,
} from './lib/autoUpdate';
import { APP_VERSION, DEFAULT_UPDATE_REPO } from './lib/version';
import { invokeNative, isNative, nativeInvoke, openTextNative, saveBinaryNative, saveTextNative } from './lib/native';
import { friendlyDeviceName } from './lib/deviceNames';
import { isLanguageCode } from './i18n/languages';
import { translate } from './i18n/translate';
import { parseMidi, writeMidi } from './lib/daw/midi';
import { parseAls } from './lib/daw/als';
import { parseRpp, writeRpp } from './lib/daw/rpp';
import { exchangeFromProject, projectFromExchange } from './lib/daw/project';

const PROJECT_KEY = 'openbeats.project.v1';
const SETTINGS_KEY = 'openbeats.settings.v1';
const AUTOSAVE_KEY = 'openbeats.autosave.v1';
const LIBRARY_KEY = 'openbeats.projects.v1';
export const AUTOSAVE_INTERVALS = [0, 2, 5, 10, 15, 30, 60] as const;

async function captureProjectPluginStates(project: Project): Promise<Project> {
  if (!project.strips.some((strip) => strip.clapPlugin)) return project;
  const captured = await captureNativePluginStates();
  if (!captured?.length) return project;

  const snapshot = structuredClone(project);
  for (const { strip_id, plugin_id, state, parameters } of captured) {
    const strip = snapshot.strips.find((candidate) => candidate.id === strip_id);
    if (strip?.clapPlugin?.id === plugin_id) {
      if (state !== null) strip.clapPlugin.state = state;
      strip.clapPlugin.parameters = {
        ...parameters,
        ...strip.clapPlugin.parameters,
      };
    }
  }
  return snapshot;
}

export function currentPattern(project: Project): Pattern | undefined {
  return project.patterns.find((p) => p.id === project.currentPattern) ?? project.patterns[0];
}

export function channelNotes(project: Project, channelId: string): Note[] {
  return currentPattern(project)?.notes[channelId] ?? [];
}

export function channelStrip(project: Project, channel: Channel): Strip | undefined {
  return project.strips.find((s) => s.id === channel.mixer);
}

export function patternById(project: Project, id: string): Pattern | undefined {
  return project.patterns.find((p) => p.id === id);
}

function loadStored<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return null;
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

export function normalizeSettings(raw: Partial<Settings> | null): Settings {
  const base = defaultSettings();
  if (!raw) return base;
  const minutes = AUTOSAVE_INTERVALS.includes(raw.autosaveMinutes as (typeof AUTOSAVE_INTERVALS)[number])
    ? (raw.autosaveMinutes as Settings['autosaveMinutes'])
    : (raw as Partial<Settings> & { autoSave?: boolean }).autoSave === false
      ? 0
      : base.autosaveMinutes;
  const storedRepo = typeof raw.updateRepo === 'string' ? raw.updateRepo.trim() : '';
  const updateRepo =
    !storedRepo || storedRepo.toLowerCase() === 'openbeats/openbeats'
      ? DEFAULT_UPDATE_REPO
      : storedRepo;
  const storedAudio = raw.audio;
  const audio = {
    outputId: typeof storedAudio?.outputId === 'string' ? storedAudio.outputId : null,
    outputLabel: typeof storedAudio?.outputLabel === 'string' ? storedAudio.outputLabel : null,
    inputId: typeof storedAudio?.inputId === 'string' ? storedAudio.inputId : null,
    lowLatency: storedAudio?.lowLatency === true,
    cueGain:
      typeof storedAudio?.cueGain === 'number' && Number.isFinite(storedAudio.cueGain)
        ? Math.max(0, Math.min(2, storedAudio.cueGain))
        : base.audio.cueGain,
    monitorGain:
      typeof storedAudio?.monitorGain === 'number' && Number.isFinite(storedAudio.monitorGain)
        ? Math.max(0, Math.min(1, storedAudio.monitorGain))
        : base.audio.monitorGain,
  };
  return {
    ...base,
    ...raw,
    language: isLanguageCode(raw.language) ? raw.language : base.language,
    updateRepo,
    autoInstallUpdates: raw.autoInstallUpdates !== false,
    lastUpdateCheck:
      typeof raw.lastUpdateCheck === 'number' && Number.isFinite(raw.lastUpdateCheck)
        ? raw.lastUpdateCheck
        : null,
    autosaveMinutes: minutes,
    audio,
    countInBars: normalizeCountIn(raw.countInBars),
    midi: {
      enabled: raw.midi?.enabled !== false,
      device: typeof raw.midi?.device === 'string' ? raw.midi.device : '',
      snapRecording: raw.midi?.snapRecording !== false,
    },
    keymap: { ...DEFAULT_KEYMAP, ...(raw.keymap ?? {}) },
    customTheme: { ...base.customTheme, ...(raw.customTheme ?? {}) },
    fxChains: Array.isArray(raw.fxChains) ? raw.fxChains : [],
    layouts: Array.isArray(raw.layouts) ? raw.layouts : [],
  };
}

export function normalizeProject(raw: unknown): Project {
  const base = blankProject();
  if (!raw || typeof raw !== 'object') return base;
  const p = raw as Partial<Project>;
  const channels = Array.isArray(p.channels) && p.channels.length ? p.channels : base.channels;
  const patterns = Array.isArray(p.patterns) && p.patterns.length ? p.patterns : base.patterns;
  const strips = Array.isArray(p.strips) && p.strips.length ? p.strips : base.strips;
  const project = {
    ...base,
    ...p,
    version: 1,
    channels: channels.map((c) => ({ ...createChannel({ preset: c.preset ?? 'kick' }), ...c })),
    patterns: patterns.map((pat) => ({ ...createPattern('Pattern', '#888', 2), ...pat, notes: pat.notes ?? {} })),
    strips: strips.map((s, i) => ({
      ...createStrip(s.id ?? i, s.name ?? 'Insert', s.color ?? '#888'),
      ...s,
      clapPlugin: s.clapPlugin ?? null,
      automation: normalizeAutomation(s.automation),
      frozen: s.frozen ?? null,
      sidechain: normalizeSidechain(s.sidechain, s.id ?? i, strips.map((x, j) => x.id ?? j)),
    })),
    mixerFolders: Array.isArray(p.mixerFolders) ? p.mixerFolders : [],
    tracks: Array.isArray(p.tracks) && p.tracks.length ? p.tracks : base.tracks,
    clips: Array.isArray(p.clips) ? p.clips : [],
    markers: normalizeMarkers(p.markers),
    // Projects written before 1.0.5 have no audioClips key; they load unchanged.
    audioClips: normalizeAudioClips(p.audioClips),
    midiLinks: normalizeMidiLinks(p.midiLinks, { strips, channels }),
    session: normalizeSession(p.session, (Array.isArray(p.tracks) && p.tracks.length ? p.tracks : base.tracks).length),
    currentPattern: patterns.some((x) => x.id === p.currentPattern) ? (p.currentPattern as string) : patterns[0].id,
    selectedChannel: channels.some((c) => c.id === p.selectedChannel) ? (p.selectedChannel as string) : channels[0].id,
    selectedStrip: typeof p.selectedStrip === 'number' ? p.selectedStrip : 0,
    updatedAt: Date.now(),
  } as Project;
  const grooves = normalizeGrooves(p.grooves);
  if (grooves) project.grooves = grooves;
  else delete project.grooves;
  normalizeTrackFolders(project);
  return project;
}

interface History {
  past: Project[];
  future: Project[];
}

export interface AppState {
  project: Project;
  savedProjects: SavedProject[];
  settings: Settings;
  ui: UIState;
  transport: {
    playing: boolean;
    songMode: boolean;
    record: boolean;
    /** Record also captures the audio input onto the Playlist. */
    recordAudio: boolean;
    /** Session view is driving playback (clip launcher). */
    sessionMode: boolean;
    /** Beats left in a recording count-in, or null when not counting in. */
    countIn: number | null;
    step: number;
    anchorStep: number;
    anchorTime: number;
  };
  history: History;
  /** What the Session view is playing and has queued (runtime only). */
  session: SessionLive;
  /** Session performance capture: armed, and the spans played so far. */
  sessionCapture: { armed: boolean; spans: CaptureSpan[] };
  /** Reference track for A/B (runtime only; the audio is not saved with the project). */
  reference: ReferenceTrack | null;
  audioReady: boolean;
  audioError: string | null;
  lastSaved: number | null;
  /** Transient; clip copy/cut/paste is intentionally not saved in the project. */
  clipClipboard: ClipClipboard | null;

  patchProject(updater: (p: Project) => void, opts?: { history?: boolean; coalesce?: string }): void;
  pushHistory(coalesce?: string): void;
  undo(): void;
  redo(): void;
  patchSettings(patch: Partial<Settings>): void;
  setUI(patch: Partial<UIState>): void;
  hint(text: string): void;
  toast(text: string): void;
  openMenu(x: number, y: number, items: MenuItem[]): void;
  closeMenu(): void;

  initAudio(): Promise<boolean>;
  togglePlay(): void;
  play(fromStep?: number): void;
  stop(): void;
  updatePlayhead(): void;
  toggleSongMode(): void;
  toggleRecord(): void;
  /** Session view: put a pattern in a slot (null clears it). One undo step. */
  assignSessionSlot(track: number, scene: number, pattern: string | null): void;
  addSessionScene(): void;
  setSessionQuantize(steps: number): void;
  /** Launches a slot: queued to the next boundary while the session plays, otherwise starts now. */
  launchSessionSlot(track: number, scene: number): void;
  launchSessionScene(scene: number): void;
  stopSessionTrack(track: number): void;
  stopSession(): void;
  /** Sets or clears a slot's follow action. */
  setSessionFollow(track: number, scene: number, follow: FollowAction | null): void;
  /** Arms or disarms recording session launches into the Playlist. Disarming commits the take. */
  toggleSessionCapture(): void;
  /** Arms audio-input recording alongside Record. */
  toggleRecordAudio(): void;
  rewind(): void;
  seek(step: number): void;
  setBpm(value: number): void;
  setSwing(value: number): void;
  toggleMetronome(): void;

  selectChannel(id: string): void;
  addChannel(preset: PresetId): void;
  /** Creates a channel, playlist track and mixer strip as one linked unit. */
  addLinkedChannel(preset: PresetId): void;
  updateChannel(id: string, patch: Partial<Channel>, coalesce?: string): void;
  removeChannel(id: string): void;
  duplicateChannel(id: string): void;
  /** Moves an existing channel onto a fresh playlist track and mixer strip. */
  relinkChannel(channelId: string): void;
  toggleStep(channelId: string, step: number): void;
  clearChannelSteps(channelId: string): void;
  /** Sets chance, ratchet or condition on the notes of one step (1 / 1 / null clear them). */
  setStepLogic(channelId: string, step: number, patch: Partial<Pick<Note, 'chance' | 'ratchet' | 'cond'>>): void;
  /** New seed: every chance step rolls again, the same way on every playback and export. */
  rerollChance(): void;
  /** Saves a groove with the project so the Piano roll can apply it. */
  saveGroove(groove: Groove): void;
  removeGroove(id: string): void;
  /** Extracts a groove from an audio clip's hits at the project tempo. */
  extractClipGroove(clipId: string): Groove | null;
  /** Groove-quantizes every note of the current pattern (all channels). */
  applyGrooveToPattern(groove: Groove, amount: number): void;
  /** Step graph: sets the velocity of the notes on each step (empty steps stay empty). */
  setStepVelocities(channelId: string, points: { step: number; vel: number }[], coalesce?: string): void;

  selectPattern(id: string): void;
  addPattern(): void;
  duplicatePattern(id?: string): void;
  renamePattern(id: string, name: string): void;
  setPatternBars(id: string, bars: number): void;
  removePattern(id: string): void;

  addNote(channelId: string, note: Omit<Note, 'id'>): void;
  updateNote(channelId: string, noteId: string, patch: Partial<Note>, coalesce?: string): void;
  removeNote(channelId: string, noteId: string): void;
  /** Replaces a channel's notes in the current pattern with `transform(notes)`; one undo step (or coalesced). */
  applyNoteTool(channelId: string, transform: (notes: Note[]) => Note[], coalesce?: string): void;
  addNotes(channelId: string, notes: Omit<Note, 'id'>[]): void;
  transposeChannel(channelId: string, semitones: number): void;

  addTrack(): void;
  updateTrack(index: number, patch: Partial<Project['tracks'][number]>, coalesce?: string): void;
  removeTrack(index: number): void;
  addMarker(start?: number): void;
  updateMarker(id: string, patch: Partial<Marker>, coalesce?: string): void;
  removeMarker(id: string): void;
  jumpMarker(direction: 1 | -1): void;
  loopFromMarker(id: string): void;
  addClip(patternId: string, track: number, start: number, len: number): void;
  updateClip(id: string, patch: Partial<Clip>, coalesce?: string): void;
  /** Batch edit pattern clips in one history entry. */
  updateClips(ids: string[], patch: Partial<Clip>, coalesce?: string): void;
  removeClip(id: string): void;
  copyClip(id: string): boolean;
  cutClip(id: string): boolean;
  pasteClipAt(atStep: number): string | null;
  splitClipAt(id: string, atStep: number): boolean;
  /** Cuts an audio clip at timeline ticks into contiguous clips, optionally snapping each start to a grid. One undo step. */
  sliceAudioClipAt(id: string, ticks: number[], snapSteps?: number | null): string[];
  addAudioClip(clip: AudioClip): void;
  updateAudioClip(id: string, patch: Partial<AudioClip>, coalesce?: string): void;
  /** Batch edit audio clips in one history entry. */
  updateAudioClips(ids: string[], patch: Partial<AudioClip>, coalesce?: string): void;
  removeAudioClip(id: string): void;
  importAudioClipFiles(files: File[], track: number, startTick: number): Promise<number>;
  /** Destructive clip edit rendered to new media; one undo step restores the original. */
  processAudioClip(id: string, process: ClipProcess): Promise<boolean>;
  /** Splits a clip into drums/bass/vocals/other clips on new tracks, in one undo step. */
  separateAudioClipStems(id: string): Promise<boolean>;

  updateStrip(id: number, patch: Partial<Strip>, coalesce?: string): void;
  /** Engine that will render and later play this project. */
  freezeEngine(project: Project): 'native' | 'web';
  /** Renders a strip once and stores it on the strip; one undo step. */
  freezeStrip(stripId: number): Promise<boolean>;
  /** Freezes every eligible member of a folder in sequence. */
  freezeFolder(folderId: string): Promise<number>;
  unfreezeStrip(stripId: number): void;
  /** Copies the frozen audio onto a new Playlist track and unfreezes. */
  convertFreezeToAudio(stripId: number): void;
  createMixerFolder(name: string, color: string, stripIds?: number[]): string;
  renameMixerFolder(id: string, name: string): void;
  recolorMixerFolder(id: string, color: string): void;
  toggleMixerFolder(id: string): void;
  deleteMixerFolder(id: string): void;
  moveStripToFolder(stripId: number, folderId: string): void;
  setMixerFolderMute(id: string, mute: boolean): void;
  setMixerFolderSolo(id: string, solo: boolean): void;
  setAutomation(stripId: number, target: AutomationTarget, points: AutomationPoint[], coalesce?: string): void;
  addStrip(): void;
  removeStrip(id: number): void;
  selectStrip(id: number): void;
  addEffect(stripId: number, type: EffectType): void;
  addEffectWithParams(stripId: number, type: EffectType, params: Record<string, number>): string;
  removeEffect(stripId: number, effectId: string): void;
  updateEffect(stripId: number, effectId: string, params: Record<string, number>, coalesce?: string): void;
  saveFxChain(stripId: number): void;
  applyFxChain(stripId: number, chainId: string): void;
  removeFxChain(chainId: string): void;
  setRoute(stripId: number, target: number): void;
  addSend(stripId: number, to: number): void;
  updateSend(stripId: number, index: number, amount: number): void;
  removeSend(stripId: number, index: number): void;
  saveWorkspaceLayout(name: string): void;
  applyWorkspaceLayout(id: string): void;
  removeWorkspaceLayout(id: string): void;

  newProject(kind: 'blank' | 'demo'): void;
  saveCurrentProject(name?: string): void;
  openSavedProject(id: string): void;
  deleteSavedProject(id: string): void;
  saveProjectFile(): void;
  openProjectFile(file: File): Promise<void>;
  /** Collect & Save: one .obeatspack with the project and every sample it uses. */
  saveProjectBundle(): Promise<void>;
  /** Media the open project points at but this computer does not have. */
  missingMedia: MediaRef[];
  /** Notes played since the last capture, recorded or not (for the Capture button). */
  captureCount: number;
  /** Retrospective capture: writes the last phrase you played into the current pattern. */
  captureMidi(): void;
  /** Points missing media at chosen files (matched by name); returns how many were relinked. */
  relinkMedia(files: File[]): Promise<number>;
  openProjectNative(): Promise<void>;
  exportWav(): Promise<void>;
  exportSong(opts: { format: ExportFormatId; quality: number; sampleRate: number; master: MasterTarget }): Promise<boolean>;
  /** Renders one WAV per mixer strip (plus audio clips) into a ZIP. */
  exportStems(opts: { sampleRate: number }): Promise<boolean>;
  /** Starts MIDI learn for a control (null cancels); the next controller move links to it. */
  learnMidi(target: MidiTarget | null): void;
  /** Loads a reference song for A/B and measures its loudness and the mix's. */
  loadReference(file: File): Promise<void>;
  /** Renders the mix offline to measure its integrated loudness for matching. */
  measureMixLoudness(): Promise<void>;
  clearReference(): void;
  /** A/B: 'mix' plays the project, 'ref' silences it and plays the reference in sync. */
  setReferenceAB(side: 'mix' | 'ref'): void;
  unlinkMidi(target: MidiTarget): void;
  importSongFile(file: File): Promise<void>;
  importSampleFiles(files: File[], replaceSelected?: boolean): Promise<void>;
  autosaveNow(): void;
  exportMidi(): Promise<void>;
  exportRpp(): Promise<void>;
  checkUpdates(silent?: boolean): Promise<void>;
  /** Launch-time signed update (desktop); falls back to checkUpdates when signing is not set up. */
  runAutoUpdate(): Promise<void>;
  /** Download the signed update if needed, then install and reopen. */
  installUpdateNow(): Promise<void>;
  /** Manual signed check from Settings; false when signed updates are unavailable. */
  checkSignedUpdates(): Promise<boolean>;
  resumeAutoUpdates(): Promise<void>;
  resetAll(): void;
  setKey(action: KeyAction, combo: string): void;
  initPersistence(): void;
}

let playTimer: ReturnType<typeof setInterval> | null = null;
let nextStep = 0;
let nextTime = 0;
/** Strips whose frozen media is missing for this playback pass; they play live. */
let frozenFallback = new Set<number>();

let lastCoalesceKey: string | null = null;
/** Timers of a running count-in; cleared by stop(). */
let countInTimers: ReturnType<typeof setTimeout>[] = [];
/** Set for the play() call that ends a count-in, so it does not count in again. */
let skipCountIn = false;

function cancelCountIn() {
  countInTimers.forEach(clearTimeout);
  countInTimers = [];
  if (useApp.getState().transport.countIn !== null) {
    useApp.setState((s) => ({ transport: { ...s.transport, countIn: null } }));
  }
}

/** Clicks one or two bars, then starts playback (and so the recording). */
function startCountIn(fromStep: number | undefined) {
  const { settings, project } = useApp.getState();
  const clicks = countInClicks(settings.countInBars, project.bpm);
  useApp.setState((s) => ({ transport: { ...s.transport, countIn: clicks.length } }));
  const native = nativeShell();
  const schedule = async () => {
    // Web Audio clicks are sample-timed; native ones go out on timers.
    // Each Web Audio click is queued by a timer that fires `lead` early, so
    // stopping the count-in cancels the clicks that have not sounded yet.
    const lead = 0.06;
    let base = 0;
    if (!native) {
      await useApp.getState().initAudio();
      if (useApp.getState().transport.countIn === null) return;
      base = (engine.ctx?.currentTime ?? 0) + lead;
    }
    for (const click of clicks) {
      countInTimers.push(
        setTimeout(() => {
          if (native) void nativePlayMetronome(click.accent).catch(() => undefined);
          else engine.click(base + click.at, click.accent);
        }, click.at * 1000),
        setTimeout(() => {
          useApp.setState((s) => ({ transport: { ...s.transport, countIn: click.beatsLeft } }));
        }, (lead + click.at) * 1000),
      );
    }
    countInTimers.push(
      setTimeout(() => {
        countInTimers = [];
        useApp.setState((s) => ({ transport: { ...s.transport, countIn: null } }));
        skipCountIn = true;
        useApp.getState().play(fromStep);
      }, (lead + countInSeconds(settings.countInBars, project.bpm)) * 1000),
    );
  };
  void schedule();
}
let lastCoalesceAt = 0;

function interleaveBuffer(buffer: AudioBuffer): Float32Array {
  const channels = buffer.numberOfChannels;
  const lanes = Array.from({ length: channels }, (_, c) => buffer.getChannelData(c));
  const out = new Float32Array(buffer.length * channels);
  for (let i = 0; i < buffer.length; i += 1) {
    for (let c = 0; c < channels; c += 1) out[i * channels + c] = lanes[c][i];
  }
  return out;
}

function seedLibrary(): SavedProject[] {
  let list = loadStored<SavedProject[]>(LIBRARY_KEY) ?? [];
  if (!list.some((entry) => entry.name === 'Tutorial')) {
    const tutorial = demoProject();
    tutorial.name = 'Tutorial';
    list = [{ id: 'tutorial', name: 'Tutorial', updatedAt: Date.now(), project: tutorial }, ...list];
    try {
      localStorage.setItem(LIBRARY_KEY, JSON.stringify(list));
    } catch {
      /* storage unavailable */
    }
  }
  return list;
}

const storedSettings = normalizeSettings(loadStored<Settings>(SETTINGS_KEY));
const storedProject = loadStored<Project>(PROJECT_KEY);
const savedProjects = seedLibrary();
const tutorialProject = savedProjects.find((entry) => entry.name === 'Tutorial')?.project;
const initialProject = storedProject ? normalizeProject(storedProject) : normalizeProject(tutorialProject ?? demoProject());

/**
 * Stores processed audio as new media (32-bit float WAV under its SHA-256),
 * registers the decoded buffer and its peaks, and returns what a clip needs to
 * point at it. Shared by clip processing and stem separation.
 */
/**
 * Saves the open project durably before an update installs: localStorage,
 * then the native recovery snapshot, flushed to disk and awaited, so a
 * restart or quit right after cannot lose the latest edits.
 */
async function saveBeforeUpdate(): Promise<void> {
  useApp.getState().autosaveNow();
  if (!isNative()) return;
  const { startSessionRecovery, recoveryUpdate } = await import('./lib/nativeAudio');
  await startSessionRecovery();
  await recoveryUpdate(JSON.stringify(useApp.getState().project));
  await nativeInvoke('recovery_flush');
}

const FREEZE_BLOCKER_TEXT: Record<string, string> = {
  master: 'The master strip cannot be frozen',
  'no-channels': 'This strip has no channels to freeze',
  'is-bus': 'This strip is fed by another strip, and v1 freezes channel strips only',
  'clap-plugin': 'A strip with a CLAP insert cannot be frozen yet',
};

function offlineDecodeContext(): BaseAudioContext | null {
  if (engine.ctx) return engine.ctx;
  const OfflineContext = window.OfflineAudioContext;
  return OfflineContext ? new OfflineContext(1, 1, 44_100) : null;
}

/**
 * Decodes the open project's audio clips into the session sample library, so
 * a reopened project plays and draws them, and records which media this
 * computer does not have (or has with different bytes) for relinking.
 */
export async function loadProjectMedia(project: Project): Promise<MediaRef[]> {
  const missing = new Map<string, MediaRef>();
  const ctx = offlineDecodeContext();
  const done = new Set<string>();
  for (const clip of project.audioClips) {
    if (done.has(clip.sample_id)) continue;
    done.add(clip.sample_id);
    const ref = clip.media_ref;
    if (getSampleBuffer(clip.sample_id)) continue;
    const bytes = await getSample(ref);
    if (!bytes || !(await verifySample(ref, bytes))) {
      missing.set(ref.hash, ref);
      continue;
    }
    if (!ctx) continue;
    try {
      const buffer = await ctx.decodeAudioData(bytes.slice(0));
      const channels = Array.from({ length: buffer.numberOfChannels }, (_, i) => buffer.getChannelData(i));
      registerSample(clip.sample_id, buffer, ref, await buildPeaksOffThread(clip.sample_id, channels));
    } catch {
      missing.set(ref.hash, ref);
    }
  }
  for (const strip of project.strips) {
    const ref = strip.frozen?.media_ref;
    if (ref && !(await getSample(ref))) missing.set(ref.hash, ref);
  }
  const list = [...missing.values()];
  // Only publish for the project that is still open.
  if (useApp.getState().project === project || useApp.getState().project.audioClips === project.audioClips) {
    useApp.setState({ missingMedia: list });
    if (list.length) {
      useApp
        .getState()
        .toast(
          translate(useApp.getState().settings.language, '{count} media files are missing. File → Relink missing media… finds them.', {
            count: list.length,
          }),
        );
    }
  }
  return list;
}

/**
 * Decodes frozen media that the session has not loaded yet. A strip whose media
 * is gone from this machine plays live for this pass, with a toast, instead of
 * going silent.
 */
async function prepareFrozenProject(
  project: Project,
  songMode: boolean,
): Promise<{ project: Project; missing: number[] }> {
  if (!songMode) return { project, missing: [] };
  const active = activeFrozenStrips(project, true);
  if (!active.size) return { project, missing: [] };
  const missing: number[] = [];
  for (const stripId of active) {
    const strip = project.strips.find((candidate) => candidate.id === stripId);
    if (!strip?.frozen) continue;
    if (getSampleBuffer(strip.frozen.sample_id)) continue;
    const ctx = offlineDecodeContext();
    if (!ctx) {
      missing.push(stripId);
      continue;
    }
    try {
      const bytes = await getSample(strip.frozen.media_ref);
      if (!bytes) {
        missing.push(stripId);
        continue;
      }
      const buffer = await ctx.decodeAudioData(bytes);
      registerSample(strip.frozen.sample_id, buffer, strip.frozen.media_ref);
    } catch {
      missing.push(stripId);
    }
  }
  if (!missing.length) return { project, missing };
  const copy = structuredClone(project);
  copy.strips.forEach((strip) => {
    if (missing.includes(strip.id) && strip.frozen) strip.frozen = null;
  });
  return { project: copy, missing };
}

/** Stores a native freeze WAV and registers its decoded buffer and peaks. */
async function commitFrozenWav(
  bytes: Uint8Array,
  name: string,
): Promise<{ ref: MediaRef; sampleId: string }> {
  const copy = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  const ref = await putSample({ bytes: copy, name, mime: 'audio/wav' });
  const ctx = offlineDecodeContext();
  if (!ctx) throw new Error('audio could not start');
  const buffer = await ctx.decodeAudioData(copy.slice(0));
  const channels = Array.from({ length: buffer.numberOfChannels }, (_, i) =>
    buffer.getChannelData(i),
  );
  const sampleId = uid('smp');
  const pyramid = await buildPeaksOffThread(sampleId, channels);
  registerSample(sampleId, buffer, ref, pyramid);
  return { ref, sampleId };
}

async function commitProcessedMedia(audio: ClipAudio, name: string): Promise<{ ref: MediaRef; sampleId: string }> {
  const length = audio.channels[0]?.length ?? 0;
  if (!length) throw new Error('the processed audio is empty');
  const ref = await putSample({ bytes: encodeFloatWav(audio), name, mime: 'audio/wav' });
  const OfflineContext = window.OfflineAudioContext;
  const ctx = engine.ctx ?? (OfflineContext ? new OfflineContext(1, 1, audio.sampleRate) : null);
  if (!ctx) throw new Error('audio could not start');
  const buffer = ctx.createBuffer(audio.channels.length, length, audio.sampleRate);
  audio.channels.forEach((lane, i) => buffer.getChannelData(i).set(lane));
  const sampleId = uid('smp');
  const pyramid = await buildPeaksOffThread(sampleId, audio.channels);
  registerSample(sampleId, buffer, ref, pyramid);
  return { ref, sampleId };
}

export const useApp = create<AppState>((set, get) => ({
  project: initialProject,
  savedProjects,
  settings: storedSettings,
  ui: {
    tab: 'playlist',
    activeLayout: null,
    browserOpen: true,
    rackWidth: 470,
    browserWidth: 232,
    lowerHeight: 46,
    hint: 'Welcome to OpenBeats — press Space to play, or take the tour from Help ▸ Tutorial.',
    contextMenu: null,
    settingsOpen: false,
    aboutOpen: false,
    learnOpen: false,
    tutorialStep: storedSettings.tutorialDone ? null : 0,
    paletteOpen: false,
    fixMixOpen: false,
    analyzerOpen: false,
    humOpen: false,
    inspireOpen: false,
    clipProcessing: null,
    freezing: null,
    clipProcessOpen: null,
    spectralOpen: null,
    slicerOpen: null,
    clipProcessKind: null,
    exchangeOpen: false,
    exportOpen: false,
    projectHubOpen: false,
    pluginsOpen: false,
    update: null,
    updateChecking: false,
    autoUpdate: { phase: 'idle' },
    exporting: null,
    midiLearn: null,
    stepGraph: false,
    referenceAB: 'mix',
    referenceMatch: true,
    toast: null,
  },
  transport: {
    playing: false,
    songMode: false,
    record: false,
    recordAudio: false,
    sessionMode: false,
    countIn: null,
    step: 0,
    anchorStep: 0,
    anchorTime: 0,
  },
  session: emptyLive(0),
  sessionCapture: { armed: false, spans: [] },
  missingMedia: [],
  captureCount: 0,
  reference: null,
  history: { past: [], future: [] },
  audioReady: false,
  audioError: null,
  lastSaved: loadStored<{ savedAt: number }>(AUTOSAVE_KEY)?.savedAt ?? null,
  clipClipboard: null,

  patchProject(updater, opts) {
    if (opts?.history !== false) get().pushHistory(opts?.coalesce);
    const next = structuredClone(get().project);
    updater(next);
    next.updatedAt = Date.now();
    set({ project: next });
    engine.sync(next);
  },

  pushHistory(coalesce) {
    const now = performance.now();
    if (coalesce && coalesce === lastCoalesceKey && now - lastCoalesceAt < 900) {
      lastCoalesceAt = now;
      return;
    }
    lastCoalesceKey = coalesce ?? null;
    // Named snapshots are throttled separately from undo, so the History panel
    // has coarse restore points without recording every keystroke.
    captureSnapshotIfDue(get().project);
    lastCoalesceAt = now;
    set((s) => ({
      history: { past: [...s.history.past.slice(-59), s.project], future: [] },
    }));
  },

  undo() {
    const { history, project } = get();
    const prev = history.past[history.past.length - 1];
    if (!prev) return;
    set({
      project: prev,
      history: { past: history.past.slice(0, -1), future: [project, ...history.future].slice(0, 60) },
    });
    engine.sync(prev);
    get().toast('Undo');
  },

  redo() {
    const { history, project } = get();
    const next = history.future[0];
    if (!next) return;
    set({
      project: next,
      history: { past: [...history.past, project].slice(-60), future: history.future.slice(1) },
    });
    engine.sync(next);
    get().toast('Redo');
  },

  patchSettings(patch) {
    set((s) => {
      const settings = { ...s.settings, ...patch };
      // Audio choices take effect immediately; write them through now instead of
      // waiting for the debounced autosave tick.
      try {
        localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
      } catch {
        /* storage can be blocked; the in-memory setting still applies */
      }
      return { settings };
    });
  },

  setUI(patch) {
    set((s) => {
      const ui = { ...s.ui, ...patch };
      // A saved layout stops being "active" as soon as its workspace geometry,
      // visibility or view changes. Comparing values keeps no-op clicks from
      // clearing the tick.
      const changed =
        ui.rackWidth !== s.ui.rackWidth ||
        ui.browserWidth !== s.ui.browserWidth ||
        ui.lowerHeight !== s.ui.lowerHeight ||
        ui.browserOpen !== s.ui.browserOpen ||
        ui.tab !== s.ui.tab;
      if (changed && patch.activeLayout === undefined) ui.activeLayout = null;
      return { ui };
    });
  },

  hint(text) {
    set((s) => ({ ui: { ...s.ui, hint: text } }));
  },

  toast(text) {
    set((s) => ({ ui: { ...s.ui, toast: text } }));
    window.setTimeout(() => {
      if (get().ui.toast === text) set((s) => ({ ui: { ...s.ui, toast: null } }));
    }, 2400);
  },

  openMenu(x, y, items) {
    set((s) => ({ ui: { ...s.ui, contextMenu: { x, y, items } } }));
  },

  closeMenu() {
    set((s) => ({ ui: { ...s.ui, contextMenu: null } }));
  },

  async initAudio() {
    // A Web Audio context is a real output stream: WebKitGTK backs it with a
    // GStreamer sink, which is how a second "openbeats" sink-input (1764 frames
    // at 44100 Hz) appeared next to the native CPAL stream. Never create one at
    // startup when the native engine owns — or is about to own — the output.
    const shell = nativeShell();
    const startup = get().settings;
    let nativeSampleRate = 0;
    if (shell) {
      const { nativePlaybackState } = await import('./lib/nativeAudio');
      const native = await nativePlaybackState();
      nativeSampleRate = native?.sample_rate ?? 0;
    }
    const mode = resolveAudioInit({
      shell,
      nativeSampleRate,
      chimePending: shell && startup.startupChime,
    });
    if (!createsWebAudio(mode)) {
      // 'native': the stream is open. 'deferred': the chime is opening it.
      // Web Audio is created on demand by the features that only exist there.
      set({ audioReady: true, audioError: null });
      return true;
    }
    const ok = await engine.ensure(get().project, get().transport.songMode);
    set({ audioReady: ok, audioError: ok ? null : engine.error });
    if (ok) engine.sync(get().project, get().transport.songMode);
    return ok;
  },

  togglePlay() {
    if (get().transport.playing || get().transport.countIn !== null) get().stop();
    else get().play();
  },

  play(fromStep) {
    if (get().transport.countIn !== null) return;
    if (!skipCountIn && wantsCountIn(get().settings.countInBars, get().transport)) {
      startCountIn(fromStep);
      return;
    }
    skipCountIn = false;
    const start = Math.max(0, fromStep ?? get().transport.step);
    const { project, transport } = get();
    const launch = (prepared: Project) => {
      if (nativeShell() && !projectHasAutomation(prepared) && !get().transport.sessionMode) {
        void startNativeFromSnapshot(start, prepared).then((ok) => {
          if (!ok) startWebAudioPlayback(start, prepared);
        });
        return;
      }
      startWebAudioPlayback(start, prepared);
    };
    if (!activeFrozenStrips(project, transport.songMode).size) {
      frozenFallback.clear();
      launch(project);
      return;
    }
    void prepareFrozenProject(project, transport.songMode)
      .then(({ project: prepared, missing }) => {
        frozenFallback = new Set(missing);
        if (missing.length) {
          const names = missing
            .map(
              (id) =>
                project.strips.find((candidate) => candidate.id === id)?.name.trim() ||
                `Insert ${id}`,
            )
            .join(', ');
          get().toast(`Frozen audio for ${names} is missing - playing live`);
        }
        launch(prepared);
      })
      .catch((error) => {
        console.warn('Could not prepare frozen audio', error);
        const copy = structuredClone(project);
        copy.strips.forEach((strip) => {
          strip.frozen = null;
        });
        frozenFallback = new Set(activeFrozenStrips(project, transport.songMode));
        get().toast('Frozen audio could not be loaded - playing live');
        launch(copy);
      });
  },

  stop() {
    cancelCountIn();
    if (playTimer) {
      clearInterval(playTimer);
      playTimer = null;
    }
    if (nativePoll) {
      clearInterval(nativePoll);
      nativePoll = null;
    }
    if (nativeActive) {
      nativeActive = false;
      void import('./lib/nativeAudio').then((mod) => mod.stopNativePlayback());
    }
    finishMidiTake();
    commitSessionCapture(get().transport.sessionMode ? get().transport.step + 1 : null);
    stopAudioClips();
    stopFrozen();
    frozenFallback.clear();
    engine.clearAutomation(get().project);
    set((s) => ({
      transport: { ...s.transport, playing: false, sessionMode: false },
      session: emptyLive(s.project.tracks.length),
    }));
  },

  updatePlayhead() {
    const { transport, project } = get();
    if (!transport.playing || nativeActive || !engine.ctx) return;
    const stepSec = stepsToSeconds(1, project.bpm);
    // Session loops never wrap the global step; each slot loops on its own.
    const total = transport.sessionMode
      ? Number.MAX_SAFE_INTEGER
      : transport.songMode
        ? songLengthSteps(project)
        : patternSteps(project, project.currentPattern);
    const elapsed = Math.max(0, engine.now - transport.anchorTime);
    const step = Math.floor(transport.anchorStep + elapsed / stepSec) % Math.max(1, total);
    if (step !== transport.step) {
      if (step < transport.step && projectHasAutomation(project)) {
        engine.scheduleAutomation(project, step, engine.now);
      }
      set((s) => ({ transport: { ...s.transport, step } }));
    }
  },

  toggleRecord() {
    const record = !get().transport.record;
    set((s) => ({ transport: { ...s.transport, record } }));
    get().hint(
      record
        ? 'Record armed — press Space to roll and play the QWERTY keys to write notes.'
        : 'Record off.',
    );
  },

  assignSessionSlot(track, scene, pattern) {
    get().patchProject((p) => {
      p.session = setSlot(sessionGrid(p), track, scene, pattern);
    });
  },

  addSessionScene() {
    get().patchProject((p) => {
      const grid = sessionGrid(p);
      p.session = setSlot(grid, 0, grid.scenes, grid.slots[0]?.[grid.scenes] ?? null);
    });
  },

  setSessionQuantize(steps) {
    get().patchProject((p) => {
      p.session = { ...sessionGrid(p), quantize: steps };
    });
  },

  launchSessionSlot(track, scene) {
    const pattern = sessionGrid(get().project).slots[track]?.[scene];
    if (!pattern) return;
    startOrQueueSession((live) => queueSlot(live, track, pattern, scene));
  },

  launchSessionScene(scene) {
    const grid = sessionGrid(get().project);
    startOrQueueSession((live) => queueScene(live, grid, scene));
  },

  stopSessionTrack(track) {
    if (!get().transport.sessionMode) return;
    set((s) => ({ session: queueStop(s.session, track) }));
  },

  stopSession() {
    if (!get().transport.sessionMode) return;
    set((s) => ({ session: queueStopAll(s.session) }));
  },

  setSessionFollow(track, scene, follow) {
    get().patchProject((p) => {
      p.session = setFollow(sessionGrid(p), track, scene, follow);
    });
  },

  toggleSessionCapture() {
    const { sessionCapture, transport } = get();
    if (sessionCapture.armed) {
      commitSessionCapture(transport.playing && transport.sessionMode ? transport.step + 1 : null);
      set({ sessionCapture: { armed: false, spans: [] } });
      return;
    }
    // Arming mid-performance starts the take with what already plays.
    const live = get().session;
    const spans = transport.playing && transport.sessionMode ? captureChanges([], emptyLive(live.active.length), live, transport.step) : [];
    set({ sessionCapture: { armed: true, spans } });
    get().hint(translate(get().settings.language, 'Capture armed: launches you play in the Session view are written to the Playlist when you stop.'));
  },

  toggleRecordAudio() {
    const recordAudio = !get().transport.recordAudio;
    set((s) => ({ transport: { ...s.transport, recordAudio } }));
    get().hint(
      recordAudio
        ? 'Audio input armed — with Record on, rolling records the input onto the Playlist.'
        : 'Audio input recording off.',
    );
  },

  toggleSongMode() {
    const songMode = !get().transport.songMode;
    set((s) => ({
      transport: { ...s.transport, songMode, sessionMode: false, step: 0 },
      ui: { ...s.ui, hint: songMode ? 'Song mode — the playlist arrangement plays.' : 'Pattern mode — the current pattern loops.' },
    }));
    if (get().transport.playing) {
      get().stop();
      get().play(0);
    }
  },

  rewind() {
    get().stop();
    set((s) => ({ transport: { ...s.transport, step: 0, anchorStep: 0 } }));
  },

  seek(step) {
    const target = Math.max(0, Math.round(step));
    const wasPlaying = get().transport.playing;
    if (wasPlaying && nativeActive) {
      // Native playback keeps the stream open and seeks the sequencer, so a
      // playhead drag does not click or drop the audio device.
      void import('./lib/nativeAudio').then((mod) => mod.nativeSetPlayhead(target));
      set((s) => ({
        transport: {
          ...s.transport,
          step: target,
          anchorStep: target,
          anchorTime: performance.now() / 1000,
        },
      }));
      return;
    }
    if (wasPlaying && engine.ctx) {
      // Keep the Web Audio context and play timer alive. Restarting the whole
      // transport on every pointer frame was the source of playhead-drag lag.
      const project = get().project;
      stopFrozen();
      nextStep = target;
      nextTime = engine.now + 0.04;
      set((s) => ({
        transport: {
          ...s.transport,
          step: target,
          anchorStep: target,
          anchorTime: nextTime,
        },
      }));
      if (engine.graph) startAudioClips(engine.ctx, engine.graph.master, project, target);
      if (projectHasAutomation(project)) {
        engine.clearAutomation(project);
        engine.scheduleAutomation(project, target, nextTime);
      }
      return;
    }
    get().stop();
    set((s) => ({ transport: { ...s.transport, step: target, anchorStep: target } }));
  },

  setBpm(value) {
    const bpm = Math.max(20, Math.min(300, value));
    get().patchProject((p) => {
      p.bpm = bpm;
    });
  },

  toggleMetronome() {
    const wasPlaying = get().transport.playing;
    const step = get().transport.step;
    get().patchProject((p) => {
      p.metronome = !p.metronome;
    });
    // The native snapshot carries the metronome flag, so restart the stream at
    // the same step to apply it mid-playback.
    if (wasPlaying) {
      get().stop();
      get().play(step);
    }
  },

  setSwing(value) {
    const swing = Math.max(0, Math.min(0.9, value));
    get().patchProject(
      (p) => {
        p.swing = swing;
      },
      { coalesce: 'swing' },
    );
  },

  selectChannel(id) {
    get().patchProject((p) => {
      p.selectedChannel = id;
    }, { history: false });
  },

  addChannel(preset) {
    const colors = ['#ff8a3d', '#ffc93c', '#6fd08c', '#4cc9f0', '#7b8cff', '#c77dff', '#ff6b9d'];
    get().patchProject((p) => {
      const index = p.channels.length;
      const id = Math.max(0, ...p.strips.map((s) => s.id)) + 1;
      const strip = createStrip(id, '', colors[index % colors.length]);
      strip.name = preset;
      p.strips.push(strip);
      const ch = createChannel({
        preset,
        color: colors[index % colors.length],
        mixer: id,
        name: preset.charAt(0).toUpperCase() + preset.slice(1),
      });
      p.channels.push(ch);
      strip.name = ch.name;
      p.selectedChannel = ch.id;
      strip.route = 0;
    });
    get().toast('Channel added');
  },

  addLinkedChannel(preset) {
    const colors = ['#ff8a3d', '#ffc93c', '#6fd08c', '#4cc9f0', '#7b8cff', '#c77dff', '#ff6b9d'];
    get().patchProject((p) => {
      const color = colors[p.channels.length % colors.length];
      const stripId = Math.max(0, ...p.strips.map((s) => s.id)) + 1;
      const strip = createStrip(stripId, '', color);
      strip.route = 0;
      p.strips.push(strip);
      const channel = createChannel({ preset, color, mixer: stripId });
      strip.name = channel.name;
      p.channels.push(channel);
      p.tracks.push({
        id: uid('tr'),
        name: channel.name,
        color,
        mute: false,
        solo: false,
        height: 92,
      });
      p.selectedChannel = channel.id;
      p.selectedStrip = stripId;
    });
    get().toast('Linked channel, playlist track and mixer strip created');
  },

  updateChannel(id, patch, coalesce) {
    get().patchProject(
      (p) => {
        const ch = p.channels.find((c) => c.id === id);
        if (!ch) return;
        Object.assign(ch, patch);
        const strip = p.strips.find((s) => s.id === ch.mixer);
        if (strip && patch.name) strip.name = patch.name;
        if (strip && patch.color) strip.color = patch.color;
      },
      { coalesce },
    );
  },

  removeChannel(id) {
    get().patchProject((p) => {
      const channel = p.channels.find((c) => c.id === id);
      if (!channel) return;
      p.channels = p.channels.filter((c) => c.id !== id);
      p.patterns.forEach((pat) => {
        delete pat.notes[id];
      });
      const stillUsed = p.channels.some((c) => c.mixer === channel.mixer);
      if (!stillUsed && channel.mixer !== 0) {
        p.strips = p.strips.filter((s) => s.id !== channel.mixer);
      }
      p.selectedChannel = p.channels[0]?.id ?? null;
    });
    get().toast('Channel removed — undo with Ctrl+Z');
  },

  duplicateChannel(id) {
    get().patchProject((p) => {
      const source = p.channels.find((c) => c.id === id);
      if (!source) return;
      const stripId = Math.max(0, ...p.strips.map((s) => s.id)) + 1;
      const clone = structuredClone(source);
      clone.id = uid('ch');
      clone.name = `${source.name} copy`;
      clone.mixer = stripId;
      p.channels.push(clone);
      const strip = createStrip(stripId, clone.name, clone.color);
      strip.effects = source.mixer ? structuredClone(p.strips.find((s) => s.id === source.mixer)?.effects ?? []).map((fx) => ({ ...fx, id: uid('fx') })) : [];
      p.strips.push(strip);
      p.patterns.forEach((pat) => {
        const notes = pat.notes[id];
        if (!notes) return;
        pat.notes[clone.id] = notes.map((n) => ({ ...n, id: uid('n') }));
      });
      p.selectedChannel = clone.id;
    });
    get().toast('Channel cloned');
  },

  relinkChannel(channelId) {
    let label = 'Channel';
    get().patchProject((p) => {
      const channel = p.channels.find((c) => c.id === channelId);
      if (!channel) return;
      label = channel.name;
      const oldId = channel.mixer;
      const oldStrip = p.strips.find((s) => s.id === oldId);
      const stripId = Math.max(0, ...p.strips.map((s) => s.id)) + 1;
      const strip = createStrip(stripId, channel.name, channel.color);
      strip.route = 0;
      // Preserve the processing the channel already had, so relinking does not
      // silently drop a mix. Effect ids are regenerated for the new strip.
      if (oldStrip) {
        strip.effects = oldStrip.effects.map((fx) => ({ ...fx, id: uid('fx'), params: { ...fx.params } }));
        strip.sends = oldStrip.sends.map((send) => ({ ...send }));
        strip.group = oldStrip.group;
        strip.gain = oldStrip.gain;
        strip.pan = oldStrip.pan;
      }
      p.strips.push(strip);
      channel.mixer = stripId;
      p.tracks.push({
        id: uid('tr'),
        name: channel.name,
        color: channel.color,
        mute: false,
        solo: false,
        height: 92,
      });
      // The previous strip is removed only when nothing else feeds it; routes and
      // sends that pointed at it move to the replacement.
      const oldUsed = p.channels.some((c) => c.id !== channelId && c.mixer === oldId);
      if (oldStrip && oldId !== 0 && !oldUsed) {
        p.strips = p.strips.filter((s) => s.id !== oldId);
        p.strips.forEach((s) => {
          if (s.route === oldId) s.route = stripId;
          s.sends.forEach((send) => {
            if (send.to === oldId) send.to = stripId;
          });
        });
        if (p.selectedStrip === oldId) p.selectedStrip = stripId;
      }
      p.selectedChannel = channelId;
      p.selectedStrip = stripId;
    });
    get().toast(`Relinked “${label}” to a new playlist track and mixer strip`);
  },

  toggleStep(channelId, step) {
    get().patchProject((p) => {
      const pat = currentPattern(p);
      const ch = p.channels.find((c) => c.id === channelId);
      if (!pat || !ch) return;
      const notes = pat.notes[channelId] ?? [];
      const existing = notes.findIndex((n) => Math.abs(n.start - step) < 0.01);
      if (existing >= 0) notes.splice(existing, 1);
      else notes.push(makeNote(ch.root + (ch.transpose ?? 0), step, ch.stepLen, 0.85));
      pat.notes[channelId] = notes;
    });
  },

  setStepLogic(channelId, step, patch) {
    get().patchProject((p) => {
      const pat = currentPattern(p);
      const notes = pat?.notes[channelId];
      if (!notes) return;
      for (const note of notes) {
        if (Math.abs(note.start - step) >= 0.01) continue;
        if ('chance' in patch) {
          const chance = Math.max(0, Math.min(1, patch.chance ?? 1));
          if (chance >= 1) delete note.chance;
          else note.chance = chance;
        }
        if ('ratchet' in patch) {
          const ratchet = Math.max(1, Math.min(8, Math.round(patch.ratchet ?? 1)));
          if (ratchet <= 1) delete note.ratchet;
          else note.ratchet = ratchet;
        }
        if ('cond' in patch) {
          if (!patch.cond || patch.cond.of < 2) delete note.cond;
          else note.cond = { n: Math.max(1, Math.min(patch.cond.of, patch.cond.n)), of: patch.cond.of };
        }
      }
    });
  },

  rerollChance() {
    get().patchProject((p) => {
      p.seed = Math.floor(Math.random() * 1_000_000) + 1;
    });
    get().toast(translate(get().settings.language, 'Chance steps re-rolled'));
  },

  saveGroove(groove) {
    get().patchProject((p) => {
      p.grooves = [...(p.grooves ?? []).filter((g) => g.id !== groove.id), groove];
    });
    get().toast(translate(get().settings.language, 'Groove “{name}” saved', { name: groove.name }));
  },

  removeGroove(id) {
    get().patchProject((p) => {
      const left = (p.grooves ?? []).filter((g) => g.id !== id);
      if (left.length) p.grooves = left;
      else delete p.grooves;
    });
  },

  extractClipGroove(clipId) {
    const { project, settings } = get();
    const say = (key: string) => get().toast(translate(settings.language, key));
    const clip = project.audioClips?.find((c) => c.id === clipId);
    const buffer = clip ? getSampleBuffer(clip.sample_id) : undefined;
    if (!clip || !buffer) {
      say('That clip’s audio is not loaded yet.');
      return null;
    }
    if (clip.reversed || clip.stretch_ratio !== 1) {
      say('Groove extraction needs an unstretched, forward clip.');
      return null;
    }
    const sr = buffer.sampleRate;
    const from = Math.floor(ticksToSeconds(clip.source_offset_ticks ?? 0, project.bpm) * sr);
    const to = Math.min(buffer.length, from + Math.ceil(ticksToSeconds(clip.length_ticks, project.bpm) * sr));
    const mono = new Float32Array(Math.max(0, to - from));
    for (let ch = 0; ch < buffer.numberOfChannels; ch++) {
      const data = buffer.getChannelData(ch);
      for (let i = 0; i < mono.length; i++) mono[i] += data[from + i] / buffer.numberOfChannels;
    }
    const window = Math.round(sr * 0.02);
    const onsets = detectTransients(mono, sr, { sensitivity: 0.5 }).map((time) => {
      const at = Math.floor(time * sr);
      let level = 0;
      for (let i = at; i < Math.min(mono.length, at + window); i++) level = Math.max(level, Math.abs(mono[i]));
      return { time, level };
    });
    const groove = grooveFromOnsets(onsets, project.bpm, clip.name ? `${clip.name} groove` : 'Audio groove');
    if (!groove) {
      say('Not enough hits in that clip to take a groove from.');
      return null;
    }
    get().saveGroove(groove);
    return groove;
  },

  applyGrooveToPattern(groove, amount) {
    get().patchProject((p) => {
      const pat = currentPattern(p);
      if (!pat) return;
      for (const [channel, notes] of Object.entries(pat.notes)) {
        pat.notes[channel] = applyGroove(notes, new Set(notes.map((n) => n.id)), groove, amount);
      }
    });
    get().toast(translate(get().settings.language, 'Groove “{name}” applied', { name: groove.name }));
  },

  setStepVelocities(channelId, points, coalesce) {
    get().patchProject(
      (p) => {
        const pat = currentPattern(p);
        if (!pat?.notes[channelId]) return;
        pat.notes[channelId] = applyStepVelocities(pat.notes[channelId], points);
      },
      { coalesce },
    );
  },

  clearChannelSteps(channelId) {
    get().patchProject((p) => {
      const pat = currentPattern(p);
      if (pat) pat.notes[channelId] = [];
    });
  },

  selectPattern(id) {
    get().patchProject((p) => {
      p.currentPattern = id;
    }, { history: false });
  },

  addPattern() {
    get().patchProject((p) => {
      const pat = createPattern(`Pattern ${p.patterns.length + 1}`, '#7b8cff', 2);
      p.patterns.push(pat);
      p.currentPattern = pat.id;
    });
    get().toast('New pattern');
  },

  duplicatePattern(id) {
    get().patchProject((p) => {
      const source = p.patterns.find((x) => x.id === (id ?? p.currentPattern));
      if (!source) return;
      const clone: Pattern = structuredClone(source);
      clone.id = uid('pat');
      clone.name = `${source.name} copy`;
      Object.keys(clone.notes).forEach((key) => {
        clone.notes[key] = clone.notes[key].map((n) => ({ ...n, id: uid('n') }));
      });
      p.patterns.push(clone);
      p.currentPattern = clone.id;
    });
  },

  renamePattern(id, name) {
    get().patchProject((p) => {
      const pat = p.patterns.find((x) => x.id === id);
      if (pat) pat.name = name;
    });
  },

  setPatternBars(id, bars) {
    get().patchProject((p) => {
      const pat = p.patterns.find((x) => x.id === id);
      if (pat) pat.bars = Math.max(1, Math.min(32, Math.round(bars)));
    });
  },

  removePattern(id) {
    get().patchProject((p) => {
      if (p.patterns.length <= 1) return;
      p.patterns = p.patterns.filter((x) => x.id !== id);
      p.clips = p.clips.filter((c) => c.pattern !== id);
      if (p.currentPattern === id) p.currentPattern = p.patterns[0].id;
    });
  },

  addNote(channelId, n) {
    get().patchProject((p) => {
      const pat = currentPattern(p);
      if (!pat) return;
      const notes = pat.notes[channelId] ?? [];
      notes.push({ ...n, id: uid('n') });
      pat.notes[channelId] = notes;
    });
  },

  updateNote(channelId, noteId, patch, coalesce) {
    get().patchProject(
      (p) => {
        const pat = currentPattern(p);
        const notes = pat?.notes[channelId];
        if (!notes) return;
        const target = notes.find((n) => n.id === noteId);
        if (target) Object.assign(target, patch);
      },
      { coalesce },
    );
  },

  removeNote(channelId, noteId) {
    get().patchProject((p) => {
      const pat = currentPattern(p);
      if (!pat?.notes[channelId]) return;
      pat.notes[channelId] = pat.notes[channelId].filter((n) => n.id !== noteId);
    });
  },

  applyNoteTool(channelId, transform, coalesce) {
    get().patchProject(
      (p) => {
        const pat = currentPattern(p);
        if (!pat) return;
        pat.notes[channelId] = transform(pat.notes[channelId] ?? []);
      },
      { coalesce },
    );
  },

  addNotes(channelId, incoming) {
    get().patchProject((p) => {
      const pat = currentPattern(p);
      if (!pat) return;
      const list = pat.notes[channelId] ?? [];
      incoming.forEach((n) => list.push({ ...n, id: uid('n') }));
      pat.notes[channelId] = list;
    });
  },

  transposeChannel(channelId, semitones) {
    get().patchProject((p) => {
      const pat = currentPattern(p);
      const notes = pat?.notes[channelId];
      if (!notes) return;
      notes.forEach((n) => {
        n.pitch = Math.max(0, Math.min(127, n.pitch + semitones));
      });
    });
    get().toast(`${semitones > 0 ? '+' : ''}${semitones} semitones`);
  },

  addTrack() {
    get().patchProject((p) => {
      p.tracks.push({
        id: uid('tr'),
        name: `Track ${p.tracks.length + 1}`,
        color: '#7b8cff',
        mute: false,
        solo: false,
        height: 92,
      });
    });
  },

  updateTrack(index, patch, coalesce) {
    get().patchProject(
      (p) => {
        const track = p.tracks[index];
        if (track) Object.assign(track, patch);
      },
      { coalesce },
    );
  },

  removeTrack(index) {
    get().patchProject((p) => {
      removeTrackAt(p, index);
      regroupTracks(p);
    });
  },

  addMarker(start) {
    const state = get();
    const at = Math.max(0, Math.round(start ?? state.transport.step));
    const markerStart = state.settings.snap ? Math.round(at / state.settings.snap) * state.settings.snap : at;
    state.patchProject((p) => {
      const same = p.markers.filter((m) => Math.abs(m.start - markerStart) < 0.001).length;
      p.markers.push({
        id: uid('mk'),
        name: same ? `Marker ${p.markers.length + 1}` : `Marker ${p.markers.length + 1}`,
        start: markerStart,
      });
      p.markers.sort((a, b) => a.start - b.start);
    });
    state.toast(`Marker at bar ${Math.floor(markerStart / (state.project.beatsPerBar * 4)) + 1}`);
  },

  updateMarker(id, patch, coalesce) {
    get().patchProject(
      (p) => {
        const marker = p.markers.find((m) => m.id === id);
        if (marker) Object.assign(marker, patch);
        p.markers = normalizeMarkers(p.markers);
      },
      { coalesce },
    );
  },

  removeMarker(id) {
    get().patchProject((p) => {
      p.markers = p.markers.filter((m) => m.id !== id);
    });
  },

  jumpMarker(direction) {
    const state = get();
    const marker =
      direction > 0
        ? nextMarker(state.project.markers, state.transport.step)
        : previousMarker(state.project.markers, state.transport.step);
    if (marker) state.seek(marker.start);
    else state.hint(direction > 0 ? 'No later marker' : 'No earlier marker');
  },

  loopFromMarker(id) {
    const state = get();
    const range = markerLoopRange(state.project.markers, id, songLengthSteps(state.project));
    if (!range) return;
    state.patchProject((p) => {
      p.loopStart = range.start;
      p.loopEnd = range.end;
      p.loop = true;
    });
    state.toast(`Looping bars ${Math.floor(range.start / (state.project.beatsPerBar * 4)) + 1}–${Math.ceil(range.end / (state.project.beatsPerBar * 4))}`);
  },

  addClip(patternId, track, start, len) {
    get().patchProject((p) => {
      p.clips.push({ id: uid('cl'), pattern: patternId, track, start: Math.max(0, start), len: Math.max(4, len) });
    });
  },

  updateClip(id, patch, coalesce) {
    get().patchProject(
      (p) => {
        const clip = p.clips.find((c) => c.id === id);
        if (clip) Object.assign(clip, patch);
      },
      { coalesce },
    );
  },

  updateClips(ids, patch, coalesce) {
    if (!ids.length) return;
    const selected = new Set(ids);
    get().patchProject(
      (p) => {
        p.clips.forEach((clip) => {
          if (selected.has(clip.id)) Object.assign(clip, patch);
        });
      },
      { coalesce },
    );
  },

  removeClip(id) {
    get().patchProject((p) => {
      p.clips = p.clips.filter((c) => c.id !== id);
    });
  },

  copyClip(id) {
    const entry = snapshotClip(get().project, id);
    if (!entry) return false;
    set({ clipClipboard: entry });
    get().hint(`${entry.kind === 'audio' ? 'Audio' : 'Pattern'} clip copied`);
    return true;
  },

  cutClip(id) {
    const entry = snapshotClip(get().project, id);
    if (!entry) return false;
    set({ clipClipboard: entry });
    if (entry.kind === 'pattern') get().removeClip(id);
    else get().removeAudioClip(id);
    get().toast('Clip cut — paste it at the playhead');
    return true;
  },

  pasteClipAt(atStep) {
    const entry = get().clipClipboard;
    if (!entry) {
      get().hint('Clipboard is empty');
      return null;
    }
    if (entry.kind === 'pattern' && !get().project.patterns.some((p) => p.id === entry.clip.pattern)) {
      get().toast('The copied pattern no longer exists');
      return null;
    }
    let newId: string | null = null;
    get().patchProject((p) => {
      const track = Math.max(0, Math.min(entry.clip.track, Math.max(0, p.tracks.length - 1)));
      if (entry.kind === 'pattern') {
        const id = uid('cl');
        newId = id;
        p.clips.push(pastePatternClip(entry.clip, atStep, track, id));
      } else {
        const id = uid('ac');
        newId = id;
        p.audioClips.push(pasteAudioClip(entry.clip, atStep, track, id));
      }
    });
    if (newId) get().toast('Clip pasted at the playhead');
    return newId;
  },

  sliceAudioClipAt(id, ticks, snapSteps) {
    const clip = get().project.audioClips.find((c) => c.id === id);
    if (!clip) return [];
    let parts = sliceAudioClip(clip, ticks, () => uid('ac'));
    if (parts.length < 2) return [];
    if (snapSteps) parts = quantizeSlices(parts, snapSteps);
    get().patchProject((p) => {
      const index = p.audioClips.findIndex((c) => c.id === id);
      if (index >= 0) p.audioClips.splice(index, 1, ...parts);
    });
    return parts.map((part) => part.id);
  },

  splitClipAt(id, atStep) {
    let split = false;
    get().patchProject((p) => {
      const patternIndex = p.clips.findIndex((clip) => clip.id === id);
      if (patternIndex >= 0) {
        const clip = p.clips[patternIndex];
        const parts = splitPatternClip(clip, atStep, () => uid('cl'));
        if (parts) {
          p.clips.splice(patternIndex, 1, ...parts);
          split = true;
        }
        return;
      }
      const audioIndex = p.audioClips.findIndex((clip) => clip.id === id);
      if (audioIndex < 0) return;
      const clip = p.audioClips[audioIndex];
      const parts = splitAudioClip(clip, atStep * TICKS_PER_STEP, () => uid('ac'));
      if (parts) {
        p.audioClips.splice(audioIndex, 1, ...parts);
        split = true;
      }
    });
    return split;
  },

  addAudioClip(clip) {
    get().patchProject((p) => {
      p.audioClips.push(clip);
    });
  },

  updateAudioClip(id, patch, coalesce) {
    get().patchProject(
      (p) => {
        const clip = p.audioClips.find((c) => c.id === id);
        if (clip) Object.assign(clip, patch);
      },
      { coalesce },
    );
  },

  updateAudioClips(ids, patch, coalesce) {
    if (!ids.length) return;
    const selected = new Set(ids);
    get().patchProject(
      (p) => {
        p.audioClips.forEach((clip) => {
          if (selected.has(clip.id)) Object.assign(clip, patch);
        });
      },
      { coalesce },
    );
  },

  removeAudioClip(id) {
    get().patchProject((p) => {
      p.audioClips = p.audioClips.filter((c) => c.id !== id);
    });
  },

  /**
   * Drop handler for playlist audio clips: decode, hash into the media store,
   * compute peak LODs off the UI thread, then commit the model clip.
   */
  async importAudioClipFiles(files, track, startTick) {
    await get().initAudio();
    const OfflineContext = window.OfflineAudioContext;
    const ctx =
      engine.ctx ??
      (nativeShell() && OfflineContext ? new OfflineContext(1, 1, 44_100) : null);
    if (!ctx) {
      get().toast('Audio could not start — click the studio and try again');
      return 0;
    }
    let cursor = Math.max(0, startTick);
    let added = 0;
    for (const file of files) {
      try {
        const bytes = await file.arrayBuffer();
        // decodeAudioData detaches its input, so hand it a copy and keep the
        // original for hashing into the media store.
        const buffer = await ctx.decodeAudioData(bytes.slice(0));
        const ref = await putSample({
          bytes,
          name: file.name,
          mime: file.type || 'audio/wav',
        });
        const sampleId = uid('smp');
        const channels = Array.from({ length: buffer.numberOfChannels }, (_, i) =>
          buffer.getChannelData(i),
        );
        // Peaks are computed on drop, never during the drag (ghost only).
        const pyramid = await buildPeaksOffThread(sampleId, channels);
        registerSample(sampleId, buffer, ref, pyramid);
        const clip = createAudioClipFromDrop({
          id: uid('ac'),
          sampleId,
          mediaRef: ref,
          name: file.name,
          bpm: get().project.bpm,
          durationSec: buffer.duration,
          track,
          startTick: cursor,
        });
        get().addAudioClip(clip);
        cursor += clip.length_ticks;
        added += 1;
      } catch (err) {
        console.warn(`Could not import audio clip “${file.name}”`, err);
        get().toast(`Could not import “${file.name}” as an audio clip`);
      }
    }
    if (added) {
      get().toast(`${added} audio clip${added === 1 ? '' : 's'} added to the Playlist`);
    }
    return added;
  },

  async processAudioClip(id, process) {
    const clip = get().project.audioClips.find((c) => c.id === id);
    const source = clip ? getSampleBuffer(clip.sample_id) : undefined;
    if (!clip || !source) {
      get().toast('This clip’s audio is not loaded yet — play it once and try again');
      return false;
    }
    if (get().ui.clipProcessing) return false;
    get().setUI({ clipProcessing: id });
    get().hint(`Processing “${clip.name}” (${processLabel(process)})…`);
    try {
      const channels = Array.from({ length: source.numberOfChannels }, (_, i) => source.getChannelData(i));
      const result = await processClipOffThread({ sampleRate: source.sampleRate, channels }, process);
      const length = result.channels[0]?.length ?? 0;
      if (!length) throw new Error('the processed clip is empty');
      const { ref, sampleId } = await commitProcessedMedia(
        result,
        processedName(clip.media_ref.name || clip.name, process),
      );
      // The clip may have been deleted while the worker ran.
      const current = get().project.audioClips.find((c) => c.id === id);
      if (!current) return false;
      get().updateAudioClip(id, processedClipPatch(current, process, ref, sampleId));
      get().toast(`“${current.name}” processed (${processLabel(process)}) — Undo restores the original`);
      return true;
    } catch (err) {
      console.warn('Clip processing failed', err);
      get().toast(`Could not process “${clip.name}”: ${err instanceof Error ? err.message : String(err)}`);
      return false;
    } finally {
      get().setUI({ clipProcessing: null });
      get().hint('');
    }
  },

  async separateAudioClipStems(id) {
    const clip = get().project.audioClips.find((c) => c.id === id);
    const source = clip ? getSampleBuffer(clip.sample_id) : undefined;
    if (!clip || !source) {
      get().toast('This clip’s audio is not loaded yet — play it once and try again');
      return false;
    }
    if (get().ui.clipProcessing) return false;
    get().setUI({ clipProcessing: id });
    get().hint(`Separating “${clip.name}” into stems…`);
    try {
      const channels = Array.from({ length: source.numberOfChannels }, (_, i) => source.getChannelData(i));
      const stems = await separateStemsOffThread({ sampleRate: source.sampleRate, channels });
      const base = (clip.media_ref.name || clip.name).replace(/\.[a-z0-9]{2,5}$/i, '');
      const made: { stem: StemName; ref: MediaRef; sampleId: string }[] = [];
      for (const stem of STEM_NAMES) {
        const { ref, sampleId } = await commitProcessedMedia(stems[stem], `${base} (${stem}).wav`);
        made.push({ stem, ref, sampleId });
      }
      const current = get().project.audioClips.find((c) => c.id === id);
      if (!current) return false;
      get().patchProject((p) => {
        const original = p.audioClips.find((c) => c.id === id);
        if (!original) return;
        const colors: Record<StemName, string> = {
          drums: '#ff9f43',
          bass: '#7b8cff',
          vocals: '#ff6b9a',
          other: '#4ecdc4',
        };
        for (const { stem, ref, sampleId } of made) {
          const track = p.tracks.length;
          p.tracks.push({
            id: uid('tr'),
            name: `${base} · ${stem}`,
            color: colors[stem],
            mute: false,
            solo: false,
            height: 92,
          });
          p.audioClips.push({
            ...structuredClone(original),
            id: uid('ac'),
            sample_id: sampleId,
            media_ref: ref,
            name: ref.name,
            track,
          });
        }
        // The stems replace the original; Undo brings it back.
        p.audioClips = p.audioClips.filter((c) => c.id !== id);
      });
      get().toast(`“${current.name}” split into drums, bass, vocals and other on new tracks — Undo restores it`);
      return true;
    } catch (err) {
      console.warn('Stem separation failed', err);
      get().toast(`Could not separate “${clip.name}”: ${err instanceof Error ? err.message : String(err)}`);
      return false;
    } finally {
      get().setUI({ clipProcessing: null });
      get().hint('');
    }
  },

  updateStrip(id, patch, coalesce) {
    get().patchProject(
      (p) => {
        const strip = p.strips.find((s) => s.id === id);
        if (strip) Object.assign(strip, patch);
      },
      { coalesce },
    );
    // Collapsing or expanding a strip changes a saved layout's group state.
    if (patch.collapsed !== undefined && get().ui.activeLayout) get().setUI({ activeLayout: null });
  },

  freezeEngine(project) {
    return nativeShell() && !projectHasAutomation(project) ? 'native' : 'web';
  },

  async freezeStrip(stripId) {
    const project = get().project;
    const strip = project.strips.find((candidate) => candidate.id === stripId);
    if (!strip) return false;
    if (get().ui.freezing !== null) {
      get().toast('A freeze is already rendering');
      return false;
    }
    const blocker = freezeBlocker(project, stripId);
    if (blocker) {
      get().toast(FREEZE_BLOCKER_TEXT[blocker] ?? 'This strip cannot be frozen');
      return false;
    }
    const engineKind = get().freezeEngine(project);
    const fingerprint = freezeFingerprint(project, stripId);
    const stripName = strip.name.trim() || `Insert ${stripId}`;
    const fileName = `${stripName} (frozen).wav`;
    get().setUI({ freezing: stripId });
    get().hint(`Freezing “${stripName}”…`);
    try {
      let media: { ref: MediaRef; sampleId: string };
      if (engineKind === 'native') {
        const { renderNativeFreeze } = await import('./lib/nativeAudio');
        const bytes = await renderNativeFreeze(project, stripId);
        media = await commitFrozenWav(bytes, fileName);
      } else {
        const buffer = await renderStripPreFader(project, stripId, {
          tailSeconds: freezeTailSeconds(strip),
        });
        const channels = Array.from({ length: buffer.numberOfChannels }, (_, i) =>
          buffer.getChannelData(i),
        );
        media = await commitProcessedMedia(
          { sampleRate: buffer.sampleRate, channels },
          fileName,
        );
      }
      const current = get().project;
      if (!current.strips.some((candidate) => candidate.id === stripId)) return false;
      get().patchProject((p) => {
        const target = p.strips.find((candidate) => candidate.id === stripId);
        if (!target) return;
        target.frozen = {
          media_ref: media.ref,
          sample_id: media.sampleId,
          engine: engineKind,
          fingerprint,
          frozen_at: Date.now(),
        };
      });
      get().toast(`“${stripName}” frozen — Undo restores the live strip`);
      return true;
    } catch (err) {
      console.warn('Freeze failed', err);
      get().toast(
        `Could not freeze “${stripName}”: ${err instanceof Error ? err.message : String(err)}`,
      );
      return false;
    } finally {
      get().setUI({ freezing: null });
      get().hint('');
    }
  },

  async freezeFolder(folderId) {
    const project = get().project;
    const members = folders
      .folderMembers(project, folderId)
      .filter((strip) => freezeBlocker(project, strip.id) === null);
    let frozen = 0;
    for (const strip of members) {
      if (await get().freezeStrip(strip.id)) frozen += 1;
    }
    if (!members.length) get().toast('This folder has no strips that can be frozen');
    return frozen;
  },

  unfreezeStrip(stripId) {
    const strip = get().project.strips.find((candidate) => candidate.id === stripId);
    if (!strip?.frozen) return;
    get().patchProject((p) => {
      const target = p.strips.find((candidate) => candidate.id === stripId);
      if (target) target.frozen = null;
    });
    get().toast(`“${strip.name.trim() || `Insert ${stripId}`}” unfrozen — Undo restores the freeze`);
  },

  convertFreezeToAudio(stripId) {
    const project = get().project;
    const strip = project.strips.find((candidate) => candidate.id === stripId);
    if (!strip?.frozen) return;
    const buffer = getSampleBuffer(strip.frozen.sample_id);
    if (!buffer) {
      get().toast('This freeze’s audio is not loaded yet — play it once and try again');
      return;
    }
    const name = strip.name.trim() || `Insert ${stripId}`;
    get().patchProject((p) => {
      const target = p.strips.find((candidate) => candidate.id === stripId);
      if (!target?.frozen) return;
      const track = p.tracks.length;
      p.tracks.push({
        id: uid('tr'),
        name: `${name} (frozen)`,
        color: target.color,
        mute: false,
        solo: false,
        height: 92,
      });
      p.audioClips.push(
        createAudioClipFromDrop({
          id: uid('ac'),
          sampleId: target.frozen.sample_id,
          mediaRef: target.frozen.media_ref,
          name: target.frozen.media_ref.name || `${name} (frozen).wav`,
          bpm: p.bpm,
          durationSec: buffer.duration,
          track,
          startTick: 0,
        }),
      );
      target.frozen = null;
    });
    get().toast(`“${name}” copied to a Playlist track — Undo restores the freeze`);
  },

  createMixerFolder(name, color, stripIds = []) {
    let created = '';
    get().patchProject((p) => {
      const made = folders.createFolder(p, name, color);
      created = made.id;
      const next = stripIds.reduce((acc, stripId) => folders.moveStripToFolder(acc, stripId, made.id), made.project);
      Object.assign(p, next);
    });
    return created;
  },

  renameMixerFolder(id, name) {
    get().patchProject((p) => Object.assign(p, folders.renameFolder(p, id, name)));
  },

  recolorMixerFolder(id, color) {
    get().patchProject((p) => Object.assign(p, folders.recolorFolder(p, id, color)));
  },

  toggleMixerFolder(id) {
    get().patchProject((p) => {
      const folder = (p.mixerFolders ?? []).find((f) => f.id === id);
      if (folder) Object.assign(p, folders.setFolderCollapsed(p, id, !folder.collapsed));
    });
    if (get().ui.activeLayout) get().setUI({ activeLayout: null });
  },

  deleteMixerFolder(id) {
    get().patchProject((p) => Object.assign(p, folders.deleteFolder(p, id)));
  },

  moveStripToFolder(stripId, folderId) {
    get().patchProject((p) => Object.assign(p, folders.moveStripToFolder(p, stripId, folderId)));
  },

  setMixerFolderMute(id, mute) {
    get().patchProject((p) => Object.assign(p, folders.setFolderMute(p, id, mute)));
  },

  setMixerFolderSolo(id, solo) {
    get().patchProject((p) => Object.assign(p, folders.setFolderSolo(p, id, solo)));
  },

  setAutomation(stripId, target, points, coalesce) {
    get().patchProject(
      (p) => {
        const strip = p.strips.find((s) => s.id === stripId);
        if (!strip) return;
        strip.automation = normalizeAutomation([
          ...strip.automation.filter((lane) => lane.target !== target),
          { target, points },
        ]);
      },
      { coalesce },
    );
  },

  addStrip() {
    let newId = 0;
    get().patchProject((p) => {
      newId = Math.max(0, ...p.strips.map((s) => s.id)) + 1;
      p.strips.push(createStrip(newId, `Insert ${newId}`, '#8ecae6'));
    });
    get().selectStrip(newId);
    get().toast('Insert added — set its input from a channel’s FX route');
  },

  removeStrip(id) {
    if (id === 0) return;
    get().patchProject((p) => {
      p.strips = p.strips.filter((s) => s.id !== id);
      p.channels.forEach((c) => {
        if (c.mixer === id) c.mixer = 0;
      });
      p.strips.forEach((s) => {
        if (s.route === id) s.route = 0;
        s.sends = s.sends.filter((send) => send.to !== id);
      });
      if (p.selectedStrip === id) p.selectedStrip = 0;
    });
  },

  selectStrip(id) {
    get().patchProject((p) => {
      p.selectedStrip = id;
    }, { history: false });
  },

  addEffect(stripId, type) {
    get().patchProject((p) => {
      const strip = p.strips.find((s) => s.id === stripId);
      if (!strip) return;
      strip.effects.push(createEffect(type));
    });
  },

  addEffectWithParams(stripId, type, params) {
    let created = '';
    get().patchProject((p) => {
      const strip = p.strips.find((s) => s.id === stripId);
      if (!strip) return;
      const fx = createEffect(type);
      fx.params = { ...fx.params, ...params };
      created = fx.id;
      strip.effects.push(fx);
    });
    return created;
  },

  removeEffect(stripId, effectId) {
    get().patchProject((p) => {
      const strip = p.strips.find((s) => s.id === stripId);
      if (!strip) return;
      strip.effects = strip.effects.filter((fx) => fx.id !== effectId);
    });
  },

  saveFxChain(stripId) {
    const strip = get().project.strips.find((s) => s.id === stripId);
    if (!strip) return;
    if (!strip.effects.length) {
      get().toast('Add an effect before saving a chain');
      return;
    }
    const base = strip.id === 0 ? 'Master' : strip.name.trim() || `Insert ${strip.id}`;
    const existing = get().settings.fxChains;
    const used = new Set(existing.map((chain) => chain.name));
    let name = `${base} chain`;
    let suffix = 2;
    while (used.has(name)) {
      name = `${base} chain ${suffix}`;
      suffix += 1;
    }
    const chain = {
      id: uid('chain'),
      name,
      effects: strip.effects.map((fx) => ({ ...fx, id: uid('fx'), params: { ...fx.params } })),
    };
    get().patchSettings({ fxChains: [...existing, chain] });
    get().toast(`Saved “${name}” (${chain.effects.length} fx)`);
  },

  applyFxChain(stripId, chainId) {
    const chain = get().settings.fxChains.find((item) => item.id === chainId);
    if (!chain) return;
    get().patchProject((p) => {
      const strip = p.strips.find((s) => s.id === stripId);
      if (!strip) return;
      strip.effects = chain.effects.map((fx) => ({ ...fx, id: uid('fx'), params: { ...fx.params } }));
    });
    get().toast(`Loaded “${chain.name}” (${chain.effects.length} fx)`);
  },

  removeFxChain(chainId) {
    get().patchSettings({
      fxChains: get().settings.fxChains.filter((chain) => chain.id !== chainId),
    });
  },

  updateEffect(stripId, effectId, params, coalesce) {
    get().patchProject(
      (p) => {
        const strip = p.strips.find((s) => s.id === stripId);
        const fx = strip?.effects.find((e) => e.id === effectId);
        if (fx) Object.assign(fx.params, params);
      },
      { coalesce },
    );
  },

  setRoute(stripId, target) {
    if (!routeIsSafe(get().project, stripId, target)) {
      get().toast('That route would create a feedback loop');
      return;
    }
    get().updateStrip(stripId, { route: target });
  },

  addSend(stripId, to) {
    if (to === stripId) return;
    if (!routeIsSafe(get().project, stripId, to)) {
      get().toast('That send would create a feedback loop');
      return;
    }
    get().patchProject((p) => {
      const strip = p.strips.find((s) => s.id === stripId);
      if (!strip || strip.sends.some((x) => x.to === to)) return;
      strip.sends.push({ to, amount: 0.25 });
    });
  },

  updateSend(stripId, index, amount) {
    get().patchProject(
      (p) => {
        const strip = p.strips.find((s) => s.id === stripId);
        if (strip?.sends[index]) strip.sends[index].amount = amount;
      },
      { coalesce: `send:${stripId}:${index}` },
    );
  },

  removeSend(stripId, index) {
    get().patchProject((p) => {
      const strip = p.strips.find((s) => s.id === stripId);
      if (strip) strip.sends.splice(index, 1);
    });
  },

  saveWorkspaceLayout(name) {
    const trimmed = name.trim();
    if (!trimmed) {
      get().toast('Name the layout first');
      return;
    }
    const { ui, project, settings } = get();
    const layout = {
      id: uid('lay'),
      name: trimmed,
      rackWidth: ui.rackWidth,
      browserWidth: ui.browserWidth,
      lowerHeight: ui.lowerHeight,
      browserOpen: ui.browserOpen,
      tab: ui.tab,
      // Folder ids of collapsed folders, plus legacy group labels of collapsed strips.
      collapsedGroups: [
        ...folders.collapsedFolderIds(project),
        ...project.strips.filter((s) => s.collapsed && s.group && !folders.folderOf(project, s)).map((s) => s.group),
      ],
    };
    get().patchSettings({
      layouts: [...settings.layouts.filter((item) => item.name !== trimmed), layout],
    });
    get().setUI({ activeLayout: layout.id });
    get().toast(`Layout “${trimmed}” saved`);
  },

  applyWorkspaceLayout(id) {
    const layout = get().settings.layouts.find((item) => item.id === id);
    if (!layout) return;
    get().setUI({
      rackWidth: layout.rackWidth,
      browserWidth: layout.browserWidth,
      lowerHeight: layout.lowerHeight,
      browserOpen: layout.browserOpen,
      tab: layout.tab,
      activeLayout: layout.id,
    });
    const groups = new Set(layout.collapsedGroups);
    get().patchProject(
      (p) => {
        Object.assign(p, folders.restoreCollapsedFolders(p, layout.collapsedGroups));
        p.strips.forEach((strip) => {
          if (strip.group && !folders.folderOf(p, strip)) strip.collapsed = groups.has(strip.group);
        });
      },
      { history: false },
    );
    get().toast(`Layout “${layout.name}” applied`);
  },

  removeWorkspaceLayout(id) {
    get().patchSettings({ layouts: get().settings.layouts.filter((layout) => layout.id !== id) });
  },

  newProject(kind) {
    get().stop();
    const project = kind === 'demo' ? demoProject() : blankProject();
    if (kind === 'blank') project.name = 'Untitled';
    set({
      project,
      history: { past: [...get().history.past, get().project].slice(-60), future: [] },
      transport: { ...get().transport, step: 0, anchorStep: 0 },
    });
    engine.sync(project);
    get().toast(kind === 'demo' ? 'Demo song loaded' : 'New project');
  },

  saveCurrentProject(name) {
    const current = get().project;
    const project = structuredClone(current);
    if (name?.trim()) project.name = name.trim();
    const now = Date.now();
    const existing = get().savedProjects.find((entry) => entry.name === project.name || entry.id === project.name);
    const entry: SavedProject = {
      id: existing?.id ?? uid('prj'),
      name: project.name,
      updatedAt: now,
      project: { ...project, updatedAt: now },
    };
    const savedProjects = existing
      ? get().savedProjects.map((item) => (item.id === existing.id ? entry : item))
      : [entry, ...get().savedProjects];
    set({ savedProjects, project: { ...project, updatedAt: now } });
    try {
      localStorage.setItem(LIBRARY_KEY, JSON.stringify(savedProjects));
    } catch {
      /* storage full */
    }
    get().toast(`Saved “${project.name}” to Projects`);
  },

  openSavedProject(id) {
    const entry = get().savedProjects.find((item) => item.id === id);
    if (!entry) return;
    const project = normalizeProject(structuredClone(entry.project));
    get().stop();
    set({
      project,
      history: { past: [...get().history.past, get().project].slice(-60), future: [] },
      transport: { ...get().transport, step: 0, anchorStep: 0 },
      ui: { ...get().ui, projectHubOpen: false },
    });
    engine.sync(project);
    get().toast(`Opened “${project.name}”`);
    void loadProjectMedia(project);
  },

  deleteSavedProject(id) {
    if (id === 'tutorial') {
      get().toast('The Tutorial project is part of the app');
      return;
    }
    const savedProjects = get().savedProjects.filter((entry) => entry.id !== id);
    set({ savedProjects });
    try {
      localStorage.setItem(LIBRARY_KEY, JSON.stringify(savedProjects));
    } catch {
      /* storage full */
    }
    get().toast('Project removed from the library');
  },

  async saveProjectFile() {
    let project: Project;
    try {
      project = await captureProjectPluginStates(get().project);
    } catch (error) {
      console.error('Could not capture CLAP plugin state', error);
      get().toast('Could not save the project because a plugin state could not be captured');
      return;
    }
    const text = JSON.stringify({ format: 'openbeats-project', version: 1, project }, null, 2);
    const filename = `${project.name.replace(/[^\w\- ]+/g, '').trim() || 'project'}.obeats`;
    // Native builds get a real OS save dialog; the browser falls back to a download.
    if (await saveTextNative(text, filename)) {
      get().toast('Project saved to disk');
      return;
    }
    downloadBlob(new Blob([text], { type: 'application/json' }), filename);
    get().toast('Project saved as .obeats');
  },

  async openProjectFile(file) {
    const language = get().settings.language;
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      let raw: unknown;
      let collected = 0;
      if (isZip(bytes)) {
        const bundle = await openBundle(bytes);
        raw = bundle.project;
        // Media goes into this computer's store under its own hash; a file
        // whose bytes do not match the recorded hash is left out (relinkable).
        for (const media of bundle.media) {
          const stored = await putSample({ bytes: media.bytes, name: media.name, mime: media.mime });
          if (stored.hash === media.hash.toLowerCase()) collected += 1;
        }
        const ctx = offlineDecodeContext();
        for (const sample of bundle.samples) {
          try {
            if (ctx) SAMPLE_BANK.set(sample.id, await ctx.decodeAudioData(sample.bytes.slice(0)));
            collected += 1;
          } catch {
            /* an undecodable sample leaves its channel silent, as before */
          }
        }
      } else {
        const parsed = JSON.parse(new TextDecoder().decode(bytes));
        raw = (parsed as { project?: unknown }).project ?? parsed;
      }
      const project = normalizeProject(raw);
      get().stop();
      set({
        project,
        history: { past: [...get().history.past, get().project].slice(-60), future: [] },
        transport: { ...get().transport, step: 0, anchorStep: 0 },
      });
      engine.sync(project);
      get().toast(
        collected
          ? translate(language, 'Opened “{name}” with {count} media files', { name: project.name, count: collected })
          : `Opened “${project.name}”`,
      );
      void loadProjectMedia(project);
    } catch (err) {
      get().toast('That file is not a valid OpenBeats project');
      console.error(err);
    }
  },

  captureMidi() {
    const state = get();
    const language = state.settings.language;
    const phrase = captureNotes(midiCapture.phrase(), {
      bpm: state.project.bpm,
      now: performance.now() / 1000,
      snap: state.settings.midi.snapRecording ? state.settings.snap || 1 : 0,
    });
    if (!phrase.notes.length) {
      state.toast(translate(language, 'Nothing to capture yet. Play something on your MIDI or computer keyboard first.'));
      return;
    }
    const channel = state.project.channels.find((c) => c.id === state.project.selectedChannel) ?? state.project.channels[0];
    if (!channel) return;
    let written = 0;
    state.patchProject((p) => {
      const pat = currentPattern(p);
      if (!pat) return;
      // Stopped: grow the pattern to hold the phrase (up to 8 bars).
      if (!phrase.rolling) pat.bars = Math.max(pat.bars, Math.min(8, Math.ceil(phrase.length / stepsPerBar(p))));
      const length = patternSteps(p, pat.id);
      const list = pat.notes[channel.id] ?? [];
      for (const n of phrase.notes) {
        if (!phrase.rolling && n.start >= length) continue;
        const start = phrase.rolling ? ((n.start % length) + length) % length : n.start;
        list.push({ id: uid('n'), pitch: n.pitch, start, len: n.len, vel: n.vel });
        written += 1;
      }
      pat.notes[channel.id] = list;
    });
    midiCapture.clear();
    set({ captureCount: 0 });
    state.toast(
      translate(language, 'Captured {count} notes into {channel}', { count: written, channel: channel.name }),
    );
  },

  async saveProjectBundle() {
    const language = get().settings.language;
    let project: Project;
    try {
      project = await captureProjectPluginStates(get().project);
    } catch (error) {
      console.error('Could not capture CLAP plugin state', error);
      get().toast('Could not save the project because a plugin state could not be captured');
      return;
    }
    const built = await buildBundle(project, {
      media: async (ref) => {
        const bytes = await getSample(ref);
        return bytes && (await verifySample(ref, bytes)) ? bytes : null;
      },
      sample: (id) => {
        const buffer = SAMPLE_BANK.get(id);
        if (!buffer) return null;
        return {
          sampleRate: buffer.sampleRate,
          channels: Array.from({ length: buffer.numberOfChannels }, (_, i) => buffer.getChannelData(i)),
        };
      },
    });
    const filename = `${project.name.replace(/[^\w\- ]+/g, '').trim() || 'project'}.${BUNDLE_EXTENSION}`;
    if (!(await saveBinaryNative(built.zip, filename))) {
      downloadBlob(new Blob([built.zip as BlobPart], { type: 'application/zip' }), filename);
    }
    get().toast(
      built.missing.length
        ? translate(language, 'Saved with {count} media files; {missing} could not be found', {
            count: built.media + built.samples,
            missing: built.missing.length,
          })
        : translate(language, 'Saved with {count} media files', { count: built.media + built.samples }),
    );
  },

  async relinkMedia(files) {
    const language = get().settings.language;
    const missing = get().missingMedia;
    const matches = matchRelinks(missing, files);
    const replaced = new Map<string, MediaRef>();
    for (const [hash, file] of matches) {
      const old = missing.find((ref) => ref.hash === hash)!;
      const ref = await putSample({ bytes: await file.arrayBuffer(), name: old.name, mime: file.type || old.mime });
      replaced.set(hash, ref);
    }
    if (replaced.size) {
      get().patchProject((p) => {
        for (const clip of p.audioClips) {
          const ref = replaced.get(clip.media_ref.hash);
          if (ref) clip.media_ref = ref;
        }
        for (const strip of p.strips) {
          const ref = strip.frozen ? replaced.get(strip.frozen.media_ref.hash) : undefined;
          if (ref && strip.frozen) strip.frozen.media_ref = ref;
        }
      });
      await loadProjectMedia(get().project);
    }
    const left = get().missingMedia.length;
    get().toast(
      left
        ? translate(language, 'Relinked {count}; {left} still missing', { count: replaced.size, left })
        : translate(language, 'Relinked {count} media files', { count: replaced.size }),
    );
    return replaced.size;
  },

  async exportWav() {
    await get().exportSong({
      format: 'wav16',
      quality: 5,
      sampleRate: 44100,
      master: get().settings.masterTarget,
    });
  },

  async exportSong({ format, quality, sampleRate, master }) {
    const state = get();
    let project: Project;
    try {
      project = await captureProjectPluginStates(state.project);
    } catch (error) {
      console.error('Could not capture CLAP plugin state for export', error);
      get().toast('Could not export because a plugin state could not be captured');
      return false;
    }
    state.stop();
    set((s) => ({ ui: { ...s.ui, exporting: { progress: 0 } } }));
    const name = project.name.replace(/[^\w\- ]+/g, '').trim() || 'openbeats';
    try {
      if (!isNative()) {
        if (format !== 'wav16') {
          get().toast('That format needs the desktop build — the browser writes 16-bit WAV');
          return false;
        }
        const blob = project.strips.some((strip) => strip.clapPlugin)
          ? await renderSongToWavWithPlugins(
              project,
              { sampleRate, master },
              processNativeClapOffline,
            )
          : await renderSongToWav(project, { sampleRate, master });
        downloadBlob(blob, master === 'none' ? `${name}.wav` : `${name}-${master}.wav`);
        get().toast(master === 'none' ? 'WAV exported — check your downloads' : `Mastered for ${master} — WAV downloaded`);
        return true;
      }

      const rendered = project.strips.some((strip) => strip.clapPlugin)
        ? await renderSongToBufferWithPlugins(project, { sampleRate }, processNativeClapOffline)
        : await renderSongToBuffer(project, { sampleRate });
      const buffer = master === 'none' ? rendered : await masterBuffer(rendered, master);
      const saved = await nativeExportAudio({
        format,
        quality,
        sampleRate,
        channels: buffer.numberOfChannels,
        pcm: interleaveBuffer(buffer),
      });
      if (!saved) {
        get().toast('The export was cancelled');
        return false;
      }
      const file = saved.split(/[\\/]/).pop() || 'audio';
      get().toast(`Saved ${file} — ${exportFormat(format).name}`);
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      if (/cancel/i.test(message)) {
        get().toast('The export was cancelled');
      } else {
        console.error(err);
        get().toast(message || 'Export failed — see the console for details');
      }
      return false;
    } finally {
      set((s) => ({ ui: { ...s.ui, exporting: null } }));
    }
  },

  async loadReference(file) {
    try {
      const { buffer, lufs } = await decodeReference(file);
      setReferenceBuffer(buffer);
      set({ reference: { name: file.name, lufs, duration: buffer.duration, mixLufs: null, measuring: false } });
      await get().measureMixLoudness();
    } catch (err) {
      console.warn('Could not load the reference', err);
      get().toast(`Could not read “${file.name}” as audio`);
    }
  },

  async measureMixLoudness() {
    const current = get().reference;
    if (!current) return;
    set({ reference: { ...current, measuring: true } });
    let mixLufs: number | null = null;
    try {
      const rendered = await renderSongToBuffer(get().project, { sampleRate: 44100, tailSeconds: 0.5 });
      const left = rendered.getChannelData(0);
      const right = rendered.numberOfChannels > 1 ? rendered.getChannelData(1) : left;
      const lufs = integratedLoudness(left, right, rendered.sampleRate);
      mixLufs = Number.isFinite(lufs) ? lufs : null;
    } catch (err) {
      console.warn('Could not measure the mix', err);
    }
    const latest = get().reference;
    if (latest) set({ reference: { ...latest, mixLufs, measuring: false } });
    if (mixLufs === null) get().toast('The mix is silent, so the reference plays at its own level');
  },

  clearReference() {
    setReferenceBuffer(null);
    set((s) => ({ reference: null, ui: { ...s.ui, referenceAB: 'mix' } }));
  },

  setReferenceAB(side) {
    if (side === 'ref' && !get().reference) return;
    get().setUI({ referenceAB: side });
  },

  learnMidi(target) {
    get().setUI({ midiLearn: target });
    if (target) get().toast('MIDI learn: move a knob or fader on your controller');
  },

  unlinkMidi(target) {
    get().patchProject((p) => {
      p.midiLinks = unlinkTarget(p.midiLinks ?? [], target);
    });
    get().toast('MIDI link removed');
  },

  async exportStems({ sampleRate }) {
    const state = get();
    let project: Project;
    try {
      project = await captureProjectPluginStates(state.project);
    } catch (error) {
      console.error('Could not capture CLAP plugin state for export', error);
      get().toast('Could not export because a plugin state could not be captured');
      return false;
    }
    state.stop();
    set((s) => ({ ui: { ...s.ui, exporting: { progress: 0 } } }));
    const name = project.name.replace(/[^\w\- ]+/g, '').trim() || 'openbeats';
    try {
      const result = await renderStemsZip(project, {
        sampleRate,
        processPlugin: isNative() ? processNativeClapOffline : undefined,
        onProgress: (done, total) => set((s) => ({ ui: { ...s.ui, exporting: { progress: total ? done / total : 0 } } })),
      });
      if (!result) {
        get().toast('Nothing to export — add channels or audio clips first');
        return false;
      }
      const file = `${name}-stems.zip`;
      if (isNative()) {
        if (!(await saveBinaryNative(result.zip, file))) {
          get().toast('The export was cancelled');
          return false;
        }
        get().toast(`Saved ${result.count} stems`);
      } else {
        downloadBlob(new Blob([result.zip as BlobPart], { type: 'application/zip' }), file);
        get().toast(`${result.count} stems exported — check your downloads`);
      }
      return true;
    } catch (err) {
      console.error(err);
      const message = err instanceof Error ? err.message : String(err);
      get().toast(message || 'Export failed — see the console for details');
      return false;
    } finally {
      set((s) => ({ ui: { ...s.ui, exporting: null } }));
    }
  },

  async openProjectNative() {
    const text = await openTextNative();
    if (!text) return;
    try {
      const parsed = JSON.parse(text);
      const project = normalizeProject(parsed.project ?? parsed);
      get().stop();
      set({
        project,
        history: { past: [...get().history.past, get().project].slice(-60), future: [] },
        transport: { ...get().transport, step: 0, anchorStep: 0 },
      });
      engine.sync(project);
      get().toast(`Opened “${project.name}”`);
    } catch {
      get().toast('That file is not a valid OpenBeats project');
    }
  },

  async importSongFile(file) {
    const ext = file.name.split('.').pop()?.toLowerCase() ?? '';
    try {
      if (ext === 'obeats' || ext === 'json') {
        await get().openProjectFile(file);
        return;
      }
      let song;
      if (ext === 'mid' || ext === 'midi' || ext === 'smf') {
        song = parseMidi(await file.arrayBuffer());
      } else if (ext === 'als') {
        song = await parseAls(await file.arrayBuffer());
      } else if (ext === 'rpp') {
        song = parseRpp(await file.text());
      } else {
        throw new Error('Unsupported file type');
      }
      const project = projectFromExchange(song);
      get().stop();
      set({
        project,
        history: { past: [...get().history.past, get().project].slice(-60), future: [] },
        transport: { ...get().transport, step: 0, anchorStep: 0 },
        ui: { ...get().ui, exchangeOpen: false, tab: 'playlist' },
      });
      engine.sync(project);
      get().toast(
        `Imported ${song.tracks.length} track${song.tracks.length === 1 ? '' : 's'} from ${
          ext === 'als' ? 'Ableton' : ext === 'rpp' ? 'REAPER' : 'MIDI'
        }`,
      );
    } catch (err) {
      console.error(err);
      get().toast(err instanceof Error ? err.message : 'That song could not be imported');
    }
  },

  async importSampleFiles(files, replaceSelected = false) {
    const audio = files.filter(
      (file) => file.type.startsWith('audio/') || /\.(wav|mp3|ogg|oga|flac|m4a|aiff?|webm)$/i.test(file.name),
    );
    if (!audio.length) {
      get().toast('Drop WAV, MP3, OGG, FLAC or AIFF files to import sounds');
      return;
    }
    await get().initAudio();
    const ctx = engine.ctx;
    if (!ctx) {
      get().toast('Audio could not start — check your browser permissions');
      return;
    }
    type Loaded = { name: string; sample: NonNullable<Channel['sample']> };
    const loaded: Loaded[] = [];
    for (const file of audio) {
      try {
        const buffer = await ctx.decodeAudioData(await file.arrayBuffer());
        const id = uid('smp');
        SAMPLE_BANK.set(id, buffer);
        const tags = analyzeSample(buffer);
        loaded.push({
          name: file.name.replace(/\.[^.]+$/, '').slice(0, 22) || 'Sample',
          sample: { id, name: file.name, root: 60, tags: tags.tags, bpm: tags.bpm, brightness: tags.brightness, kind: tags.type },
        });
      } catch {
        /* skip files the platform cannot decode */
      }
    }
    if (!loaded.length) {
      get().toast('Those audio files could not be decoded');
      return;
    }
    const colors = ['#ff8a3d', '#ffc93c', '#6fd08c', '#4cc9f0', '#7b8cff', '#c77dff', '#ff6b9d'];
    get().patchProject((p) => {
      loaded.forEach((item, i) => {
        const selected = p.channels.find((c) => c.id === p.selectedChannel) ?? p.channels[0];
        if (replaceSelected && i === 0 && selected) {
          Object.assign(selected, { preset: 'sample', name: item.name, sample: item.sample, gain: 0.85 });
          return;
        }
        const index = p.channels.length;
        const stripId = Math.max(0, ...p.strips.map((s) => s.id)) + 1;
        const color = colors[index % colors.length];
        const strip = createStrip(stripId, item.name, color);
        strip.route = 0;
        const channel = createChannel({ preset: 'sample', name: item.name, color, mixer: stripId, sample: item.sample, gain: 0.85 });
        p.channels.push(channel);
        p.strips.push(strip);
        p.selectedChannel = channel.id;
      });
    });
    const failed = audio.length - loaded.length;
    get().toast(
      `Imported ${loaded.length} sound${loaded.length === 1 ? '' : 's'}${failed ? ` · ${failed} could not be decoded` : ''}`,
    );
  },

  autosaveNow() {
    try {
      const savedAt = Date.now();
      localStorage.setItem(PROJECT_KEY, JSON.stringify(get().project));
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(get().settings));
      localStorage.setItem(AUTOSAVE_KEY, JSON.stringify({ savedAt }));
      set({ lastSaved: savedAt });
    } catch {
      /* storage full or blocked */
    }
    // Mirror the autosave into the native recovery thread, which flushes a
    // hidden .recovery file at most every 30 seconds.
    if (isNative()) {
      const snapshot = JSON.stringify(get().project);
      void import('./lib/nativeAudio')
        .then(async ({ startSessionRecovery, recoveryUpdate }) => {
          await startSessionRecovery();
          await recoveryUpdate(snapshot);
        })
        .catch(() => {
          /* recovery is best effort */
        });
    }
  },

  async exportMidi() {
    const project = get().project;
    const song = exchangeFromProject(project);
    if (!song.tracks.length) {
      get().toast('Add some notes before exporting MIDI');
      return;
    }
    const bytes = writeMidi(song);
    const name = `${project.name.replace(/[^\w\- ]+/g, '').trim() || 'openbeats'}.mid`;
    if (await saveBinaryNative(bytes, name)) get().toast('MIDI saved to disk');
    else {
      downloadBlob(new Blob([bytes as BlobPart], { type: 'audio/midi' }), name);
      get().toast('MIDI exported — open it in any DAW');
    }
  },

  async exportRpp() {
    const project = get().project;
    const song = exchangeFromProject(project);
    if (!song.tracks.length) {
      get().toast('Add some notes before exporting a REAPER project');
      return;
    }
    const text = writeRpp(song);
    const name = `${project.name.replace(/[^\w\- ]+/g, '').trim() || 'openbeats'}.rpp`;
    if (await saveTextNative(text, name)) get().toast('REAPER project saved');
    else {
      downloadBlob(new Blob([text], { type: 'text/plain' }), name);
      get().toast('REAPER project exported');
    }
  },

  async runAutoUpdate() {
    if (!isNative()) {
      await get().checkUpdates(true);
      return;
    }
    const setAuto = (next: AutoUpdateState) => set((s) => ({ ui: { ...s.ui, autoUpdate: next } }));
    const status = await nativeInvoke<UpdaterStatus>('updater_status');
    if (!status?.signed_feed) {
      // Signing not set up yet (or a fork): keep the notify-only checker.
      await get().checkUpdates(true);
      return;
    }
    const launchProject = get().project;
    const launchHistory = get().history.past.length;
    let stopProgress: (() => void) | undefined;
    try {
      const { listen } = await import('@tauri-apps/api/event');
      stopProgress = await listen<{ downloaded: number; total: number | null }>(
        'openbeats://update-progress',
        ({ payload }) => {
          const current = get().ui.autoUpdate;
          if (current.phase !== 'downloading' || !payload.total) return;
          setAuto({ ...current, progress: Math.min(1, payload.downloaded / payload.total) });
        },
      );
    } catch {
      // Progress is cosmetic; the update still works without it.
    }
    try {
      await runLaunchUpdate({
        autoInstall: get().settings.autoInstallUpdates,
        status: async () => status,
        check: () => invokeNative<AvailableUpdate | null>('updater_check', { manual: false }),
        download: () => invokeNative<AvailableUpdate>('updater_download', { manual: false }),
        install: (restart) => invokeNative('updater_install', { restart }),
        arm: (armed) => invokeNative('updater_arm_install_on_quit', { armed }),
        save: saveBeforeUpdate,
        now: () => performance.now(),
        edits: () =>
          get().project !== launchProject || get().history.past.length !== launchHistory ? 1 : 0,
        playing: () => get().transport.playing,
        setState: (next) => {
          setAuto(next);
          if (next.phase === 'error') {
            get().toast(
              translate(get().settings.language, 'The update could not be installed: {detail}', {
                detail: next.error ?? 'unknown error',
              }),
            );
          }
        },
      });
    } finally {
      stopProgress?.();
    }
  },

  async installUpdateNow() {
    const setAuto = (next: AutoUpdateState) => set((s) => ({ ui: { ...s.ui, autoUpdate: next } }));
    const current = get().ui.autoUpdate;
    // The launch check may already be downloading this update; a second click
    // must not start another download (the Rust side refuses that too).
    if (!canStartInstall(current.phase)) return;
    const about = current.version ? { version: current.version, build: current.build } : {};
    try {
      setAuto({ ...current, phase: 'downloading', progress: 0 });
      const ready = await invokeNative<AvailableUpdate>('updater_download', { manual: true });
      setAuto({ phase: 'installing', version: ready.version, build: ready.build });
      await saveBeforeUpdate();
      await invokeNative('updater_install', { restart: true });
    } catch (err) {
      const detail = err instanceof Error ? err.message : String(err);
      // A cancelled admin prompt is not fatal: keep offering the update.
      setAuto({ phase: 'idle', ...about, error: detail });
      get().toast(translate(get().settings.language, 'The update could not be installed: {detail}', { detail }));
    }
  },

  async checkSignedUpdates() {
    if (!isNative()) return false;
    const status = await nativeInvoke<UpdaterStatus>('updater_status');
    if (!status?.signed_feed) return false;
    set((s) => ({ ui: { ...s.ui, updateChecking: true } }));
    try {
      const found = await invokeNative<AvailableUpdate | null>('updater_check', { manual: true });
      if (found) {
        set((s) => ({ ui: { ...s.ui, autoUpdate: { phase: 'idle', version: found.version, build: found.build } } }));
        get().toast(
          translate(get().settings.language, 'OpenBeats {version} is available', {
            version: `${found.version} (build ${found.build})`,
          }),
        );
      } else {
        get().toast(translate(get().settings.language, 'You are on the latest build'));
      }
    } catch {
      get().toast(translate(get().settings.language, 'Could not reach the update server. Try again later.'));
    } finally {
      get().patchSettings({ lastUpdateCheck: Date.now() });
      set((s) => ({ ui: { ...s.ui, updateChecking: false } }));
    }
    return true;
  },

  async resumeAutoUpdates() {
    await nativeInvoke('updater_resume');
    set((s) => ({ ui: { ...s.ui, autoUpdate: { phase: 'idle' } } }));
    await get().runAutoUpdate();
  },

  async checkUpdates(silent = false) {
    if (get().ui.updateChecking) return;
    set((s) => ({ ui: { ...s.ui, updateChecking: true } }));
    const info = await checkForUpdate(APP_VERSION, get().settings.updateRepo);
    set((s) => ({ ui: { ...s.ui, updateChecking: false, update: info } }));
    get().patchSettings({ lastUpdateCheck: Date.now() });
    if (info) {
      get().toast(
        translate(get().settings.language, 'OpenBeats {version} is available', { version: info.version }),
      );
    } else if (!silent) {
      get().toast(translate(get().settings.language, 'You are on the latest build'));
    }
  },

  resetAll() {
    localStorage.removeItem(PROJECT_KEY);
    localStorage.removeItem(SETTINGS_KEY);
    window.location.reload();
  },

  setKey(action, combo) {
    set((s) => ({ settings: { ...s.settings, keymap: { ...s.settings.keymap, [action]: combo } } }));
  },

  initPersistence() {
    let timer: number | null = null;
    let lastProject = get().project;
    let lastSettings = get().settings;
    let dirty = false;
    const save = () => {
      if (!get().settings.autosaveMinutes) return;
      get().autosaveNow();
      dirty = false;
    };
    const schedule = () => {
      if (timer) window.clearInterval(timer);
      timer = null;
      const minutes = get().settings.autosaveMinutes;
      if (!minutes) return;
      timer = window.setInterval(() => {
        if (dirty) save();
      }, minutes * 60_000);
    };
    useApp.subscribe((state) => {
      if (state.project !== lastProject) {
        lastProject = state.project;
        dirty = true;
      }
      if (state.settings !== lastSettings) {
        lastSettings = state.settings;
        dirty = true;
        try {
          localStorage.setItem(SETTINGS_KEY, JSON.stringify(lastSettings));
        } catch {
          /* storage full or blocked */
        }
        schedule();
      }
    });
    schedule();
    window.addEventListener('pagehide', () => {
      if (get().settings.autosaveMinutes) save();
    });
  },
}));

function tick() {
  const state = useApp.getState();
  const ctx = engine.ctx;
  if (!ctx || !state.transport.playing) return;
  const { transport } = state;
  const project = frozenFallback.size
    ? {
        ...state.project,
        strips: state.project.strips.map((strip) =>
          frozenFallback.has(strip.id) ? { ...strip, frozen: null } : strip,
        ),
      }
    : state.project;
  const stepSec = stepsToSeconds(1, project.bpm);
  const session = transport.sessionMode;
  const total = session
    ? Number.MAX_SAFE_INTEGER
    : transport.songMode
      ? songLengthSteps(project)
      : patternSteps(project, project.currentPattern);
  const frozenChannels = session ? new Set<string>() : frozenChannelIds(project, transport.songMode);
  let guard = 0;
  while (nextTime < ctx.currentTime + 0.15 && guard < 128) {
    const local = ((nextStep % total) + total) % total;
    if (session) {
      const live = useApp.getState().session;
      const grid = sessionGrid(project);
      const followed = applyFollowActions(live, grid, nextStep, stepsPerBar(project));
      const next = advanceSession(followed, nextStep, grid.quantize);
      if (next !== live) {
        const capture = useApp.getState().sessionCapture;
        useApp.setState({
          session: next,
          ...(capture.armed ? { sessionCapture: { armed: true, spans: captureChanges(capture.spans, live, next, nextStep) } } : {}),
        });
      }
    }
    // The Web Audio transport extends clip windows on loop wraps. Native
    // playback renders clips directly from the CPAL callback.
    if (transport.songMode) {
      advanceAudioClips(project, local);
      advanceFrozen(ctx, project, local, nextTime, stepSec);
    }
    if (!session && !project.loop && nextStep >= total) {
      state.stop();
      return;
    }
    const events = session
      ? eventsAtSessionStep(project, useApp.getState().session, nextStep)
      : transport.songMode
        ? eventsAtSongStep(project, local)
        : eventsAtPatternStep(project, project.currentPattern, local, Math.floor(nextStep / total));
    for (const event of events) {
      if (frozenChannels.has(event.channelId)) continue;
      if (!isChannelAudible(project, event.channelId)) continue;
      const channel = project.channels.find((c) => c.id === event.channelId);
      if (!channel) continue;
      const swing = swingOffset(local, project.swing, stepSec);
      engine.triggerChannel(
        channel,
        event.pitch,
        event.vel * (event.gain ?? 1),
        nextTime + swing + (event.offset ?? 0) * stepSec,
        event.lenSteps * stepSec * 0.96,
      );
    }
    if (project.metronome && local % 4 === 0) {
      engine.click(nextTime, local % 16 === 0);
    }
    nextStep += 1;
    nextTime += stepSec;
    guard += 1;
  }
}

/** Preview a channel from the browser/rack, initialising audio on demand. */
export function previewChannel(channel: Channel) {
  previewPitch(channel, channel.root);
}

/* ------------------------------------------------------------------ *
 * Native (Rust/CPAL) transport
 * ------------------------------------------------------------------ */

let nativeActive = false;

/** Whether the native Rust engine (not Web Audio) is the one playing. */
export function isNativePlaying(): boolean {
  return nativeActive;
}
let nativePoll: number | null = null;

/** Clock used by the visual playhead; native and Web Audio use different epochs. */
export function transportNow(): number {
  return nativeActive ? performance.now() / 1000 : engine.now;
}

import { createsWebAudio, resolveAudioInit } from './lib/audioInit';
import { MidiTake, type MidiEvent, type RecordedNote } from './lib/midi';
import * as folders from './model/mixerFolders';
import { captureIfDue as captureSnapshotIfDue } from './lib/snapshots';

/** True inside the Tauri shell, where the Rust engine can take the transport. */
function nativeShell(): boolean {
  if (typeof window === 'undefined') return false;
  return Boolean((window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__);
}

async function startNativeFromSnapshot(
  start: number,
  playbackProject: Project = useApp.getState().project,
): Promise<boolean> {
  try {
    const { buildPlaybackSnapshot, configureNativeAudio, nativePlaybackState, startNativePlayback } = await import(
      './lib/nativeAudio'
    );
    const { transport, settings } = useApp.getState();
    const project = playbackProject;
    const current = await nativePlaybackState();
    if (!current || current.sample_rate <= 0) {
      // The startup chime normally opens the saved device; this covers a disabled
      // chime and the first play after launch.
      await configureNativeAudio(settings.audio);
    }
    if (transport.songMode) {
      const media = new Map<string, { hash: string; extension: string }>();
      for (const clip of project.audioClips) {
        const extension = playlistMediaExtension(clip.media_ref.name, clip.media_ref.mime);
        media.set(`${clip.media_ref.hash}.${extension}`, {
          hash: clip.media_ref.hash,
          extension,
        });
      }
      for (const strip of project.strips) {
        if (!strip.frozen) continue;
        const extension = playlistMediaExtension(
          strip.frozen.media_ref.name,
          strip.frozen.media_ref.mime,
        );
        media.set(`${strip.frozen.media_ref.hash}.${extension}`, {
          hash: strip.frozen.media_ref.hash,
          extension,
        });
      }
      for (const item of media.values()) {
        if (await nativeHasPlaylistMedia(item.hash, item.extension)) continue;
        const ref =
          project.audioClips.find((clip) => clip.media_ref.hash === item.hash)?.media_ref ??
          project.strips.find((strip) => strip.frozen?.media_ref.hash === item.hash)?.frozen
            ?.media_ref;
        if (ref && ref.bytes > 500 * 1024 * 1024) {
          throw new Error(`The source media “${ref.name}” exceeds the 500 MB desktop cache limit.`);
        }
        const bytes = ref ? await getSample(ref) : null;
        if (!ref || !bytes || !(await verifySample(ref, bytes))) {
          throw new Error(`The source media for hash ${item.hash.slice(0, 8)} is missing or damaged.`);
        }
        await nativeCachePlaylistMedia(item.hash, item.extension, bytes);
      }
    }
    const snapshot = buildPlaybackSnapshot(project, transport.songMode, start);
    const status = await startNativePlayback(snapshot);
    if (!status) return false;
    const outputName = settings.audio.outputLabel || friendlyDeviceName(status.device);

    nativeActive = true;
    if (playTimer) {
      clearInterval(playTimer);
      playTimer = null;
    }
    useApp.setState((s) => ({
      audioReady: true,
      audioError: null,
      transport: {
        ...s.transport,
        playing: true,
        anchorStep: start,
        anchorTime: performance.now() / 1000,
        step: start,
      },
      ui: { ...s.ui, hint: `Playing natively on ${outputName} — Space to stop.` },
    }));
    if (nativePoll) clearInterval(nativePoll);
    nativePoll = window.setInterval(() => {
      void pollNativeTransport();
    }, 60);
    return true;
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error('Could not prepare native Playlist audio', error);
    useApp.getState().toast(`Native audio clips could not be loaded: ${message}`);
    return false;
  }
}

async function pollNativeTransport() {
  const { nativePlaybackState } = await import('./lib/nativeAudio');
  const state = await nativePlaybackState();
  if (!state) return;
  const store = useApp.getState();
  if (!state.playing) {
    if (store.transport.playing) store.stop();
    return;
  }
  // Pattern mode may send several loops unrolled (step chance and
  // conditions); the playhead still shows the position inside the pattern.
  const step = store.transport.songMode
    ? state.step
    : state.step % patternSteps(store.project, store.project.currentPattern);
  if (step !== store.transport.step) {
    lastNativeStepAt = performance.now();
    useApp.setState((s) => ({ transport: { ...s.transport, step } }));
  }
}

function startWebAudioPlayback(
  start: number,
  playbackProject: Project = useApp.getState().project,
) {
  void (async () => {
    let ok = await useApp.getState().initAudio();
    // On the desktop the native stream may own the output, so initAudio leaves
    // Web Audio alone; features that only run on Web Audio (automation and the
    // Session view) create it on demand here.
    if (ok && !engine.ctx) ok = await engine.ensure(useApp.getState().project, useApp.getState().transport.songMode);
    return ok;
  })().then((ok) => {
    if (!ok || !engine.ctx) {
      useApp.getState().toast(engine.error ?? 'Audio could not start — click the studio and try again');
      return;
    }
    const songMode = useApp.getState().transport.songMode;
    engine.sync(playbackProject, songMode);
    if (playTimer) clearInterval(playTimer);
    nextStep = Math.max(0, start);
    nextTime = engine.now + 0.08;
    useApp.setState((s) => ({
      transport: {
        ...s.transport,
        playing: true,
        anchorStep: nextStep,
        anchorTime: nextTime,
        step: nextStep,
      },
      ui: { ...s.ui, hint: 'Playing — Space to stop, L toggles pattern/song mode.' },
    }));
    if (engine.ctx && engine.graph) {
      startAudioClips(engine.ctx, engine.graph.master, playbackProject, nextStep);
      if (projectHasAutomation(playbackProject)) {
        engine.scheduleAutomation(playbackProject, nextStep, nextTime);
      }
    }
    playTimer = setInterval(() => tick(), 20);
  });
}

/* ------------------------------------------------------------------ *
 * Audio takes
 * ------------------------------------------------------------------ */

type TakeTransport = Pick<AppState['transport'], 'playing' | 'record' | 'recordAudio'>;

/** Whether a transport change starts or ends an audio take. */
export function audioTakeEdge(prev: TakeTransport, next: TakeTransport): 'start' | 'stop' | null {
  const was = prev.playing && prev.record && prev.recordAudio;
  const is = next.playing && next.record && next.recordAudio;
  return was === is ? null : is ? 'start' : 'stop';
}

let takeStartTick = 0;
let takeStartedAt = 0;
let takeBusy: Promise<void> = Promise.resolve();

async function beginAudioTake() {
  const { settings } = useApp.getState();
  takeStartTick = Math.max(0, Math.round(transportPositionSteps() * TICKS_PER_STEP));
  takeStartedAt = performance.now();
  try {
    const { startAudioTake } = await import('./lib/audioTake');
    await startAudioTake(settings.audio.inputId);
    useApp.getState().hint('Recording the audio input…');
  } catch (error) {
    takeStartedAt = 0;
    useApp.getState().toast(`Audio recording could not start: ${error instanceof Error ? error.message : String(error)}`);
  }
}

async function endAudioTake() {
  if (!takeStartedAt) return;
  const seconds = (performance.now() - takeStartedAt) / 1000;
  takeStartedAt = 0;
  useApp.getState().hint('');
  try {
    const { stopAudioTake } = await import('./lib/audioTake');
    const file = await stopAudioTake();
    if (!file) return;
    const state = useApp.getState();
    const length = secondsToTicks(seconds, state.project.bpm);
    let track = freeRecordingTrack(state.project, takeStartTick, length);
    if (track >= state.project.tracks.length) {
      state.addTrack();
      track = useApp.getState().project.tracks.length - 1;
    }
    await useApp.getState().importAudioClipFiles([file], track, takeStartTick);
  } catch (error) {
    useApp.getState().toast(`The audio take was lost: ${error instanceof Error ? error.message : String(error)}`);
  }
}

/** Starts or stops audio takes as Record, the audio arm and the transport change. Call once. */
export function watchAudioTakes(): () => void {
  return useApp.subscribe((state, prev) => {
    const edge = audioTakeEdge(prev.transport, state.transport);
    if (!edge) return;
    // Serialise so a quick stop/start never overlaps two takes.
    takeBusy = takeBusy.then(edge === 'start' ? beginAudioTake : endAudioTake);
  });
}

/** Gain the reference plays at: matched to the mix when matching is on. */
function referenceGain(state: AppState): number {
  const ref = state.reference;
  if (!ref || !state.ui.referenceMatch) return 1;
  return matchGain(ref.lufs, ref.mixLufs);
}

/**
 * Keeps reference A/B in step with the transport: while B is selected the mix
 * is silenced and the reference plays from the song position. Call once.
 */
export function watchReference(): () => void {
  let lastStep = -1;
  return useApp.subscribe((state, prev) => {
    const listening = Boolean(state.reference) && state.ui.referenceAB === 'ref';
    const wasListening = Boolean(prev.reference) && prev.ui.referenceAB === 'ref';
    const playing = state.transport.playing;
    const masterGain = state.project.masterGain;
    // The native engine takes its master gain from the snapshot at Play, so
    // re-apply the mute whenever playback starts as well as on A/B changes.
    if (listening !== wasListening || (playing && !prev.transport.playing) || masterGain !== prev.project.masterGain) {
      engine.setMixMuted(listening, masterGain);
      if (nativeShell()) void setNativeMasterGain(listening ? 0 : masterGain).catch(() => undefined);
    }
    const shouldPlay = listening && playing;
    const step = state.transport.step;
    const jumped = playing && step < lastStep;
    lastStep = playing ? step : -1;
    if (!shouldPlay) {
      if (referencePlaying()) stopReference();
      return;
    }
    const gain = referenceGain(state);
    if (!referencePlaying() || jumped || !wasListening) {
      const seconds = transportPositionSteps() * stepsToSeconds(1, state.project.bpm);
      playReference(referenceOffset(seconds, state.reference!.duration), gain);
    } else if (gain !== referenceGain(prev)) {
      setReferenceGain(gain);
    }
  });
}

/* ------------------------------------------------------------------ *
 * MIDI keyboard
 * ------------------------------------------------------------------ */

/** Releases for held MIDI auditions, by pitch. */
const heldMidi = new Map<number, () => void>();
let midiTake: MidiTake | null = null;
let midiTakeChannel: string | null = null;
let midiTakeWrote = false;
let lastNativeStepAt = 0;

/** The playhead as a fractional 16th step, for recording played notes. */
export function transportPositionSteps(): number {
  const { transport, project } = useApp.getState();
  const stepSec = stepsToSeconds(1, project.bpm);
  if (nativeActive) {
    const since = lastNativeStepAt ? (performance.now() - lastNativeStepAt) / 1000 : 0;
    return transport.step + Math.min(0.999, since / stepSec);
  }
  if (!engine.ctx || !transport.playing) return transport.step;
  return transport.anchorStep + Math.max(0, engine.now - transport.anchorTime) / stepSec;
}

function holdPitch(channel: Channel, pitch: number, velocity: number) {
  heldMidi.get(pitch)?.();
  if (nativeShell()) {
    void import('./lib/nativeAudio')
      .then(({ nativePlayTestNote }) =>
        nativePlayTestNote({
          preset: channel.preset,
          pitch,
          velocity,
          gain: channel.gain,
          pan: channel.pan,
          root: channel.root,
          attack: channel.attack,
          decay: channel.decay,
          release: channel.release,
          tone: channel.tone,
          hold: true,
        }),
      )
      .catch(() => {});
    heldMidi.set(pitch, () => {
      void import('./lib/nativeAudio')
        .then(({ nativeReleaseTestNote }) => nativeReleaseTestNote(pitch))
        .catch(() => {});
    });
    return;
  }
  if (!engine.ctx) {
    // The first key press starts Web Audio; that note itself stays silent.
    void useApp
      .getState()
      .initAudio()
      .catch(() => false);
    return;
  }
  heldMidi.set(pitch, engine.previewHold(channel, pitch, velocity));
}

function releasePitch(pitch: number) {
  heldMidi.get(pitch)?.();
  heldMidi.delete(pitch);
}

/** Writes finished take notes into the current pattern; the take's first write is its undo step. */
function writeTakeNotes(notes: RecordedNote[]) {
  const channelId = midiTakeChannel;
  if (!notes.length || !channelId) return;
  const first = !midiTakeWrote;
  midiTakeWrote = true;
  useApp.getState().patchProject(
    (p) => {
      const pat = currentPattern(p);
      if (!pat) return;
      const length = patternSteps(p, pat.id);
      const list = pat.notes[channelId] ?? [];
      for (const n of notes) {
        const start = ((n.start % length) + length) % length;
        list.push({ id: uid('n'), pitch: n.pitch, start, len: n.len, vel: n.vel });
      }
      pat.notes[channelId] = list;
    },
    { history: first },
  );
}

/** Everything played outside a recording, for retrospective capture. */
const midiCapture = new MidiCaptureBuffer();

function rememberForCapture(event: CaptureEvent) {
  midiCapture.push(event);
  if (event.type === 'on') useApp.setState({ captureCount: midiCapture.notes });
}

/**
 * A computer-keyboard note (no key-up is tracked): remembered as one step
 * long. Skipped while recording, which writes it directly.
 */
export function captureKeyNote(pitch: number, velocity = 0.9) {
  const { transport, project } = useApp.getState();
  if (transport.record && transport.playing) return;
  const time = performance.now() / 1000;
  const step = transport.playing ? transportPositionSteps() : null;
  const stepSec = stepsToSeconds(1, project.bpm);
  rememberForCapture({ type: 'on', pitch, vel: velocity, time, step });
  midiCapture.push({ type: 'off', pitch, time: time + stepSec, step: step === null ? null : step + 1 });
}

/** Ends the current take: notes still held are written at the playhead. */
export function finishMidiTake() {
  if (midiTake) writeTakeNotes(midiTake.finish(transportPositionSteps()));
  midiTake = null;
  midiTakeChannel = null;
  midiTakeWrote = false;
}

/** One parsed MIDI message: audition the selected channel, and record while armed and playing. */
/** A controller move: completes MIDI learn, or drives every linked control. */
function handleMidiCc(event: Extract<MidiEvent, { type: 'cc' }>) {
  const state = useApp.getState();
  const learning = state.ui.midiLearn;
  if (learning) {
    state.patchProject((p) => {
      p.midiLinks = learnLink(p.midiLinks ?? [], event.controller, event.channel, learning);
    });
    state.setUI({ midiLearn: null });
    state.toast(`Linked to ${linkLabel({ controller: event.controller, midiChannel: event.channel })}`);
    return;
  }
  for (const link of linksForCc(state.project.midiLinks, event.controller, event.channel)) {
    const value = ccToValue(link.target, event.value);
    const coalesce = `midi:${event.channel}:${event.controller}`;
    if (link.target.kind === 'strip') state.updateStrip(link.target.id, { [link.target.param]: value }, coalesce);
    else state.updateChannel(link.target.id, { [link.target.param]: value }, coalesce);
  }
}

export function handleMidiEvent(event: MidiEvent, at: number = transportPositionSteps()) {
  if (event.type === 'cc') return handleMidiCc(event);
  const { project, transport, settings } = useApp.getState();
  const channel = project.channels.find((c) => c.id === project.selectedChannel) ?? project.channels[0];
  if (!channel) return;
  if (event.type === 'on') holdPitch(channel, event.pitch, event.velocity);
  else if (event.type === 'off') releasePitch(event.pitch);

  if (!(transport.record && transport.playing)) {
    if (midiTake) finishMidiTake();
    const step = transport.playing ? at : null;
    const time = performance.now() / 1000;
    rememberForCapture(
      event.type === 'on'
        ? { type: 'on', pitch: event.pitch, vel: event.velocity, time, step }
        : event.type === 'off'
          ? { type: 'off', pitch: event.pitch, time, step }
          : { type: 'pedal', down: event.down, time, step },
    );
    return;
  }
  if (!midiTake) {
    midiTake = new MidiTake({ snap: settings.midi.snapRecording ? settings.snap || 1 : 0 });
    midiTakeChannel = channel.id;
    midiTakeWrote = false;
  }
  const done =
    event.type === 'on'
      ? midiTake.noteOn(event.pitch, event.velocity, at)
      : event.type === 'off'
        ? midiTake.noteOff(event.pitch, at)
        : midiTake.pedal(event.down, at);
  writeTakeNotes(done);
}

export function previewPitch(channel: Channel, pitch: number) {
  // Native builds audition through CPAL, independent of the transport; the
  // Web Audio path is only for the browser demo.
  if (nativeShell()) {
    void import('./lib/nativeAudio').then(({ nativePlayTestNote }) =>
      nativePlayTestNote({
        preset: channel.preset,
        pitch,
        gain: channel.gain,
        pan: channel.pan,
        root: channel.root,
        attack: channel.attack,
        decay: channel.decay,
        release: channel.release,
        tone: channel.tone,
      }),
    );
    return;
  }
  const state = useApp.getState();
  void state.initAudio().then(() => {
    if (engine.ctx) engine.preview(channel, pitch);
  });
}

/* ------------------------------------------------------------------ *
 * Session view
 * ------------------------------------------------------------------ */

/** The project's slot grid, sized to its tracks. */
export function sessionGrid(project: Project) {
  return normalizeSession(project.session, project.tracks.length);
}

/**
 * Queues a change while the session plays; otherwise starts session playback
 * at step 0 with the change applied at once. Session playback always uses the
 * Web Audio scheduler, because launches change what plays while it runs.
 */
/**
 * Writes the captured performance to the Playlist after everything already
 * there (rounded up to a bar), as one undo step. `endStep` closes slots that
 * still play; null when the session is not running.
 */
function commitSessionCapture(endStep: number | null) {
  const state = useApp.getState();
  const { sessionCapture } = state;
  if (!sessionCapture.armed || !sessionCapture.spans.length) return;
  const spans = closeCapture(sessionCapture.spans, endStep ?? Math.max(...sessionCapture.spans.map((s) => s.end ?? s.start)));
  useApp.setState({ sessionCapture: { armed: true, spans: [] } });
  const { project } = state;
  const spb = stepsPerBar(project);
  const end = Math.max(
    project.clips.reduce((max, c) => Math.max(max, c.start + c.len), 0),
    project.audioClips.reduce((max, c) => Math.max(max, (c.start_tick + c.length_ticks) / TICKS_PER_STEP), 0),
  );
  const at = Math.ceil(end / spb) * spb;
  const clips = captureToClips(spans, at, spb).filter((clip) => clip.track < project.tracks.length);
  if (!clips.length) return;
  state.patchProject((p) => {
    for (const clip of clips) p.clips.push({ id: uid('cl'), ...clip });
  });
  state.toast(
    translate(state.settings.language, 'Captured {count} clips to the Playlist at bar {bar}', {
      count: clips.length,
      bar: at / spb + 1,
    }),
  );
}

function startOrQueueSession(change: (live: SessionLive) => SessionLive) {
  const state = useApp.getState();
  if (state.transport.playing && state.transport.sessionMode) {
    useApp.setState((s) => ({ session: change(s.session) }));
    return;
  }
  if (state.transport.playing) state.stop();
  const empty = emptyLive(state.project.tracks.length);
  const live = advanceSession(change(empty), 0, 1);
  useApp.setState((s) => ({
    session: live,
    sessionCapture: s.sessionCapture.armed ? { armed: true, spans: captureChanges([], empty, live, 0) } : s.sessionCapture,
    transport: { ...s.transport, sessionMode: true, songMode: false, step: 0, anchorStep: 0 },
  }));
  useApp.getState().play(0);
}
