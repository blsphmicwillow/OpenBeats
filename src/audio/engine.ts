import type { BaseAudioContext } from './audio-context-types';
import type { Channel, Project } from '../model/types';
import { createEffectNode, type EffectNode } from './effects';
import { playClick, playVoice } from './instruments';
import { scheduleMixerAutomation } from './automation';
import { laneFor } from '../model/automation';
import { activeFrozenStrips } from '../model/freeze';
import { stepsToSeconds, stripAudible } from './sequencer';
import { DUCK_ATTACK, DUCK_HOLD, DUCK_RELEASE, duckLevel, duckTargets } from '../model/sidechain';

export interface StripNodes {
  id: number;
  input: GainNode;
  /** Sidechain dip, before the fader; 1 when not ducking. */
  duck: GainNode;
  fader: GainNode;
  panner: StereoPannerNode;
  mute: GainNode;
  analyser: AnalyserNode;
  post: GainNode;
  effects: Map<string, EffectNode>;
  sends: GainNode[];
  meter: Float32Array<ArrayBuffer>;
  level: number;
}

export interface Graph {
  ctx: BaseAudioContext;
  master: GainNode;
  strips: Map<number, StripNodes>;
  masterStrip: StripNodes;
}

/** Routes must never loop back into themselves. */
export function routeIsSafe(project: Project, stripId: number, target: number): boolean {
  if (target === stripId) return false;
  const byId = new Map(project.strips.map((s) => [s.id, s]));
  let cursor = target;
  let hops = 0;
  while (cursor !== 0 && hops < 64) {
    if (cursor === stripId) return false;
    const strip = byId.get(cursor);
    if (!strip) return true;
    cursor = strip.route;
    hops += 1;
  }
  return true;
}

export function buildGraph(
  ctx: BaseAudioContext,
  project: Project,
  frozen: Set<number> = new Set(),
): Graph {
  const strips = new Map<number, StripNodes>();
  const master = ctx.createGain();
  master.gain.value = project.masterGain;

  for (const strip of project.strips) {
    const input = ctx.createGain();
    const duck = ctx.createGain();
    const fader = ctx.createGain();
    const panner = ctx.createStereoPanner();
    const mute = ctx.createGain();
    // Start from the strip's own state. Live playback syncs these again, but
    // an offline render (song export, stems) only ever sees these values.
    fader.gain.value = Math.pow(Math.max(0, strip.gain), 1.5);
    panner.pan.value = Math.max(-1, Math.min(1, strip.pan));
    mute.gain.value = stripAudible(project, strip.id) ? 1 : 0;
    const analyser = ctx.createAnalyser();
    analyser.fftSize = 1024;
    analyser.smoothingTimeConstant = 0.3;
    const post = ctx.createGain();

    const effects = new Map<string, EffectNode>();
    let node: AudioNode = input;
    // A frozen strip plays post-insert audio, so it builds no insert chain.
    for (const fx of frozen.has(strip.id) ? [] : strip.effects) {
      if (fx.bypass) continue;
      const built = createEffectNode(ctx, fx);
      node.connect(built.input);
      node = built.output;
      effects.set(fx.id, built);
    }
    node.connect(duck);
    duck.connect(fader);
    fader.connect(panner);
    panner.connect(mute);
    mute.connect(analyser);
    analyser.connect(post);

    strips.set(strip.id, {
      id: strip.id,
      input,
      duck,
      fader,
      panner,
      mute,
      analyser,
      post,
      effects,
      sends: [],
      meter: new Float32Array(new ArrayBuffer(analyser.fftSize * 4)),
      level: 0,
    });
  }

  for (const strip of project.strips) {
    const node = strips.get(strip.id);
    if (!node) continue;
    if (strip.id === 0) {
      node.post.connect(master);
      continue;
    }
    const target = strips.get(strip.route) ?? strips.get(0);
    node.post.connect((target ?? node).input);
    for (const send of strip.sends) {
      const sendTarget = strips.get(send.to);
      if (!sendTarget) continue;
      const g = ctx.createGain();
      g.gain.value = send.amount;
      node.post.connect(g);
      g.connect(sendTarget.input);
      node.sends.push(g);
    }
  }

  master.connect(ctx.destination);
  const masterStrip = strips.get(0)!;
  return { ctx, master, strips, masterStrip };
}

/** One sidechain dip on `param` at `when`: fast down, short hold, smooth release. */
export function duckParam(param: AudioParam, when: number, amount: number) {
  param.setTargetAtTime(duckLevel(amount), when, DUCK_ATTACK / 3);
  param.setTargetAtTime(1, when + DUCK_HOLD, DUCK_RELEASE / 3);
}

/** Dips every strip keyed from `keyStrip` for a note at `when`. */
export function scheduleDucks(graph: Graph, project: Pick<Project, 'strips'>, keyStrip: number, when: number) {
  for (const target of duckTargets(project, keyStrip)) {
    const node = graph.strips.get(target.id);
    if (node) duckParam(node.duck.gain, when, target.sidechain!.amount);
  }
}

function topologyKey(project: Project, frozen: Set<number> = new Set()): string {
  const frozenKey = [...frozen].sort((a, b) => a - b).join(',');
  return `${frozenKey}::${project.strips
    .map(
      (s) =>
        `${s.id}>${s.route}:${s.effects
          .filter((e) => !e.bypass)
          .map((e) => `${e.id}/${e.type}`)
          .join('+')}:${s.sends.map((x) => x.to).join(',')}`,
    )
    .join('|')}`;
}

export class AudioEngine {
  ctx: AudioContext | null = null;
  graph: Graph | null = null;
  private project: Project | null = null;
  private key = '';
  private songMode = true;
  private automationActive = false;
  /** Reference A/B: the mix is silenced while the reference plays. */
  private mixMuted = false;
  error: string | null = null;

  /**
   * Resumes WebKit's audio pipeline and pushes one silent buffer through it.
   * WebKitGTK can leave resume() pending forever when the page was backgrounded,
   * so every wait is bounded and the context state is checked afterwards.
   */
  async unlock(): Promise<boolean> {
    if (!this.ctx) return false;
    if (this.ctx.state === 'running') return true;
    try {
      await Promise.race([
        this.ctx.resume(),
        new Promise<void>((_, reject) => window.setTimeout(() => reject(new Error('Audio resume timed out')), 1500)),
      ]);
    } catch {
      /* fall through to the state check and a silent-buffer kick */
    }
    if ((this.ctx.state as string) === 'running') {
      try {
        const buffer = this.ctx.createBuffer(1, 1, 22050);
        const source = this.ctx.createBufferSource();
        source.buffer = buffer;
        source.connect(this.ctx.destination);
        source.start(0);
      } catch {
        /* harmless */
      }
    }
    const running = (this.ctx.state as string) === 'running';
    this.error = running
      ? null
      : 'Audio is suspended by the system. Click the studio or check your GStreamer/PulseAudio installation.';
    return running;
  }

  async ensure(project: Project, songMode = this.songMode): Promise<boolean> {
    this.project = project;
    this.songMode = songMode;
    if (!this.ctx) {
      try {
        const Ctor = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
        this.ctx = new Ctor({ latencyHint: 'interactive' });
      } catch (err) {
        this.error = err instanceof Error ? err.message : 'Audio is unavailable in this browser.';
        return false;
      }
    }
    if (!this.graph) this.rebuild(project, songMode);
    else this.sync(project, songMode);
    const running = await this.unlock();
    if (!running) return false;
    this.error = null;
    return true;
  }

  private rebuild(project: Project, songMode = this.songMode) {
    if (!this.ctx) return;
    this.disposeGraph();
    const frozen = activeFrozenStrips(project, songMode);
    this.graph = buildGraph(this.ctx, project, frozen);
    if (this.mixMuted) this.graph.master.gain.value = 0;
    this.key = topologyKey(project, frozen);
    this.sync(project, songMode);
  }

  private disposeGraph() {
    if (!this.graph) return;
    this.graph.strips.forEach((s) => {
      s.effects.forEach((fx) => fx.dispose());
      s.input.disconnect();
      s.fader.disconnect();
      s.panner.disconnect();
      s.mute.disconnect();
      s.analyser.disconnect();
      s.post.disconnect();
      s.sends.forEach((g) => g.disconnect());
    });
    this.graph.master.disconnect();
    this.graph = null;
  }

  /** Applies mixer state; rebuilds only when routing/insert topology changed. */
  sync(project: Project, songMode = this.songMode) {
    this.project = project;
    this.songMode = songMode;
    const frozen = activeFrozenStrips(project, songMode);
    if (!this.ctx || !this.graph) return;
    const key = topologyKey(project, frozen);
    if (key !== this.key) {
      this.rebuild(project, songMode);
      return;
    }
    const anySolo = project.strips.some((s) => s.solo && s.id !== 0);
    const now = this.ctx.currentTime;
    for (const strip of project.strips) {
      const node = this.graph.strips.get(strip.id);
      if (!node) continue;
      const audible = !strip.mute && (!anySolo || strip.solo || strip.id === 0);
      const volumeAutomated = this.automationActive && laneFor(strip, 'volume').points.length > 0;
      const panAutomated = this.automationActive && laneFor(strip, 'pan').points.length > 0;
      if (!volumeAutomated) node.fader.gain.setTargetAtTime(Math.pow(strip.gain, 1.5), now, 0.01);
      if (!panAutomated) node.panner.pan.setTargetAtTime(strip.pan, now, 0.01);
      node.mute.gain.setTargetAtTime(audible ? 1 : 0, now, 0.008);
      strip.sends.forEach((send, i) => {
        const g = node.sends[i];
        if (g) g.gain.setTargetAtTime(send.amount, now, 0.01);
      });
      strip.effects.forEach((fx) => {
        const built = node.effects.get(fx.id);
        if (built) built.update(fx.params);
      });
    }
    this.graph.master.gain.setTargetAtTime(this.mixMuted ? 0 : project.masterGain, now, 0.02);
  }

  /** Starts Web Audio automation for the arrangement pass beginning at `fromStep`. */
  scheduleAutomation(project: Project, fromStep: number, startAtSec: number) {
    if (!this.ctx || !this.graph) return;
    scheduleMixerAutomation(this.graph, project, {
      fromStep,
      startAtSec,
      stepSec: stepsToSeconds(1, project.bpm),
    });
    this.automationActive = true;
  }

  /** Cancels scheduled ramps and restores the static mixer values. */
  clearAutomation(project: Project) {
    if (!this.ctx || !this.graph) return;
    const now = this.ctx.currentTime;
    for (const strip of project.strips) {
      const node = this.graph.strips.get(strip.id);
      if (!node) continue;
      if (laneFor(strip, 'volume').points.length) node.fader.gain.cancelScheduledValues(now);
      if (laneFor(strip, 'pan').points.length) node.panner.pan.cancelScheduledValues(now);
    }
    this.automationActive = false;
    this.sync(project);
  }

  setMasterGain(value: number) {
    if (this.ctx && this.graph) this.graph.master.gain.setTargetAtTime(this.mixMuted ? 0 : value, this.ctx.currentTime, 0.02);
  }

  /** Silences the mix (for reference A/B) without touching the project. */
  setMixMuted(muted: boolean, masterGain: number) {
    this.mixMuted = muted;
    if (this.ctx && this.graph) this.graph.master.gain.setTargetAtTime(muted ? 0 : masterGain, this.ctx.currentTime, 0.02);
  }

  /** RMS-ish level 0..1 for a strip, decayed so meters fall smoothly. */
  level(stripId: number): number {
    const node = this.graph?.strips.get(stripId);
    if (!node || !this.ctx) return 0;
    node.analyser.getFloatTimeDomainData(node.meter);
    let sum = 0;
    for (let i = 0; i < node.meter.length; i += 1) sum += node.meter[i] * node.meter[i];
    const rms = Math.sqrt(sum / node.meter.length);
    const target = Math.min(1, rms * 3.2);
    node.level = target > node.level ? target : node.level * 0.88;
    return node.level;
  }

  stripInput(stripId: number): AudioNode | null {
    return this.graph?.strips.get(stripId)?.input ?? null;
  }

  triggerChannel(channel: Channel, pitch: number, vel: number, when: number, durSec: number, stripId?: number) {
    if (!this.ctx || !this.graph) return;
    const target = this.stripInput(stripId ?? channel.mixer);
    if (!target) return;
    playVoice(this.ctx, target, channel, pitch, vel, when, durSec);
    if (this.project) scheduleDucks(this.graph, this.project, stripId ?? channel.mixer, when);
  }

  preview(channel: Channel, pitch?: number) {
    if (!this.ctx) return;
    this.triggerChannel(channel, pitch ?? channel.root, 0.9, this.ctx.currentTime + 0.02, 0.35);
  }

  /**
   * Starts a held audition (MIDI keyboard) and returns its release. The voice
   * plays into its own gain node, which fades over the channel's release on
   * note-off; held notes stop after 30 s at most.
   */
  previewHold(channel: Channel, pitch: number, velocity: number): () => void {
    const ctx = this.ctx;
    const target = this.graph ? this.stripInput(channel.mixer) : null;
    if (!ctx || !target) return () => {};
    const gate = ctx.createGain();
    gate.connect(target);
    playVoice(ctx, gate, channel, pitch, velocity, ctx.currentTime + 0.005, 30);
    let released = false;
    return () => {
      if (released) return;
      released = true;
      const now = ctx.currentTime;
      const fade = 0.03 + Math.max(0, channel.release ?? 0.25) * 0.8;
      gate.gain.setValueAtTime(gate.gain.value, now);
      gate.gain.linearRampToValueAtTime(0, now + fade);
      window.setTimeout(() => gate.disconnect(), (fade + 0.1) * 1000);
    };
  }

  /** Resumes the context inside the current gesture. WebKitGTK needs one. */
  async ensureRunning(): Promise<boolean> {
    if (!this.ctx) return false;
    if ((this.ctx.state as string) === 'running') return true;
    try {
      await this.ctx.resume();
    } catch {
      /* the state check below reports the real answer */
    }
    return (this.ctx.state as string) === 'running';
  }

  /**
   * Auditions a decoded sample through the master bus. The browser build has no
   * native preview stream, so this is the only path that can make a one-shot
   * audible there. Returns false instead of failing quietly, so the caller can
   * say why nothing happened.
   */
  previewBuffer(buffer: AudioBuffer): boolean {
    if (!this.ctx || (this.ctx.state as string) !== 'running') return false;
    const source = this.ctx.createBufferSource();
    source.buffer = buffer;
    source.connect(this.graph?.master ?? this.ctx.destination);
    source.start();
    return true;
  }

  click(when: number, accent: boolean) {
    if (!this.ctx || !this.graph) return;
    playClick(this.ctx, this.graph.master, when, accent);
  }

  private scopeTap: { master: GainNode; left: AnalyserNode; right: AnalyserNode; buf: [Float32Array<ArrayBuffer>, Float32Array<ArrayBuffer>] } | null = null;

  /**
   * The latest ~0.68 s of master audio (left, right) for the analyzer panel.
   * Taps the master bus with a splitter and two analysers on first use and
   * re-taps when the graph is rebuilt.
   */
  masterScope(): { sampleRate: number; left: Float32Array; right: Float32Array } | null {
    const ctx = this.ctx;
    const master = this.graph?.master;
    if (!ctx || !master) return null;
    if (this.scopeTap?.master !== master) {
      const splitter = ctx.createChannelSplitter(2);
      const left = ctx.createAnalyser();
      const right = ctx.createAnalyser();
      left.fftSize = right.fftSize = 32768;
      master.connect(splitter);
      splitter.connect(left, 0);
      splitter.connect(right, 1);
      this.scopeTap = {
        master,
        left,
        right,
        buf: [new Float32Array(new ArrayBuffer(32768 * 4)), new Float32Array(new ArrayBuffer(32768 * 4))],
      };
    }
    const tap = this.scopeTap;
    tap.left.getFloatTimeDomainData(tap.buf[0]);
    tap.right.getFloatTimeDomainData(tap.buf[1]);
    return { sampleRate: ctx.sampleRate, left: tap.buf[0], right: tap.buf[1] };
  }

  get now(): number {
    return this.ctx?.currentTime ?? 0;
  }

  dispose() {
    this.disposeGraph();
    void this.ctx?.close();
    this.ctx = null;
  }
}

export const engine = new AudioEngine();
