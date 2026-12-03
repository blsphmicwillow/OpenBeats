/**
 * Launch-time automatic updates.
 *
 * Rust does every update operation (check, signed download, install,
 * relaunch) behind the `updater_*` commands; this module only decides *when*.
 * The rule: restart without asking only early in a session, before the user
 * has changed anything and while nothing is playing. Otherwise the update
 * waits, a banner offers "Restart now", and it installs when the app quits.
 * Every failure is silent: an unreachable GitHub must never get in the way.
 */

export type AutoUpdatePhase = 'idle' | 'checking' | 'downloading' | 'ready' | 'installing' | 'paused' | 'error';

export interface AutoUpdateState {
  phase: AutoUpdatePhase;
  /** Semver core of the available update. */
  version?: string;
  build?: number;
  /** Download progress 0..1, when known. */
  progress?: number;
  error?: string;
}

/** Mirrors the Rust `AvailableUpdate`. */
export interface AvailableUpdate {
  version: string;
  build: number;
  notes: string;
  date?: string | null;
}

/** Mirrors the Rust `UpdaterStatus`. */
export interface UpdaterStatus {
  version: string;
  build: number;
  signed_feed: boolean;
  paused: boolean;
  ready: AvailableUpdate | null;
}

/** How long after launch an automatic restart is still unobtrusive. */
export const RESTART_WINDOW_MS = 20_000;

export function canRestartNow(input: { elapsedMs: number; edits: number; playing: boolean }): boolean {
  return input.elapsedMs <= RESTART_WINDOW_MS && input.edits === 0 && !input.playing;
}

/** A second click while a download or install is running must not start another. */
export function canStartInstall(phase: AutoUpdatePhase): boolean {
  return phase !== 'downloading' && phase !== 'installing';
}

export interface LaunchDeps {
  autoInstall: boolean;
  status(): Promise<UpdaterStatus>;
  check(): Promise<AvailableUpdate | null>;
  download(): Promise<AvailableUpdate>;
  install(restart: boolean): Promise<void>;
  arm(armed: boolean): Promise<void>;
  /** Saves the open project durably before anything installs. */
  save(): Promise<void>;
  /** Milliseconds since launch. */
  now(): number;
  /** Project edits made since launch. */
  edits(): number;
  playing(): boolean;
  setState(state: AutoUpdateState): void;
}

export async function runLaunchUpdate(d: LaunchDeps): Promise<AutoUpdatePhase> {
  let status: UpdaterStatus;
  try {
    status = await d.status();
  } catch {
    return 'idle';
  }
  if (!status.signed_feed) return 'idle';
  if (status.paused) {
    d.setState({ phase: 'paused' });
    return 'paused';
  }

  d.setState({ phase: 'checking' });
  let found: AvailableUpdate | null;
  try {
    found = await d.check();
  } catch {
    d.setState({ phase: 'idle' });
    return 'idle';
  }
  if (!found) {
    d.setState({ phase: 'idle' });
    return 'idle';
  }
  const about = { version: found.version, build: found.build };
  if (!d.autoInstall) {
    // Notify only: the banner offers the update.
    d.setState({ phase: 'idle', ...about });
    return 'idle';
  }

  d.setState({ phase: 'downloading', progress: 0, ...about });
  try {
    await d.download();
  } catch {
    d.setState({ phase: 'idle' });
    return 'idle';
  }

  if (canRestartNow({ elapsedMs: d.now(), edits: d.edits(), playing: d.playing() })) {
    d.setState({ phase: 'installing', ...about });
    try {
      await d.save();
      await d.install(true);
    } catch (err) {
      // A cancelled admin prompt or a read-only install folder must never
      // leave the "Updating…" overlay over a usable app.
      d.setState({ phase: 'error', ...about, error: err instanceof Error ? err.message : String(err) });
      return 'error';
    }
    return 'installing';
  }
  await d.arm(true);
  d.setState({ phase: 'ready', ...about });
  return 'ready';
}
