import { describe, expect, it, vi } from 'vitest';
import {
  canRestartNow,
  canStartInstall,
  runLaunchUpdate,
  type AutoUpdateState,
  type AvailableUpdate,
  type LaunchDeps,
  type UpdaterStatus,
} from './autoUpdate';

const UPDATE: AvailableUpdate = { version: '1.1.1', build: 58, notes: '', date: null };
const STATUS: UpdaterStatus = { version: '1.1.1', build: 57, signed_feed: true, paused: false, ready: null };

function deps(overrides: Partial<LaunchDeps> = {}) {
  const states: AutoUpdateState[] = [];
  const d: LaunchDeps = {
    autoInstall: true,
    status: vi.fn(async () => STATUS),
    check: vi.fn(async () => UPDATE),
    download: vi.fn(async () => UPDATE),
    install: vi.fn(async () => {}),
    arm: vi.fn(async () => {}),
    save: vi.fn(async () => {}),
    now: () => 5_000,
    edits: () => 0,
    playing: () => false,
    setState: (s) => states.push(s),
    ...overrides,
  };
  return { d, states };
}

describe('canRestartNow', () => {
  it('allows a restart early in a session with no edits and the transport stopped', () => {
    expect(canRestartNow({ elapsedMs: 19_999, edits: 0, playing: false })).toBe(true);
  });
  it('never restarts after 20 seconds, after an edit, or while playing', () => {
    expect(canRestartNow({ elapsedMs: 20_001, edits: 0, playing: false })).toBe(false);
    expect(canRestartNow({ elapsedMs: 1_000, edits: 1, playing: false })).toBe(false);
    expect(canRestartNow({ elapsedMs: 1_000, edits: 0, playing: true })).toBe(false);
  });
});

describe('canStartInstall', () => {
  it('only starts when nothing is downloading or installing', () => {
    expect(canStartInstall('idle')).toBe(true);
    expect(canStartInstall('ready')).toBe(true);
    expect(canStartInstall('paused')).toBe(true);
    expect(canStartInstall('error')).toBe(true);
    expect(canStartInstall('downloading')).toBe(false);
    expect(canStartInstall('installing')).toBe(false);
  });
});

describe('runLaunchUpdate', () => {
  it('installs and restarts when the update is ready early', async () => {
    const { d, states } = deps();
    await expect(runLaunchUpdate(d)).resolves.toBe('installing');
    expect(d.install).toHaveBeenCalledWith(true);
    expect(d.arm).not.toHaveBeenCalled();
    expect(states.at(-1)).toMatchObject({ phase: 'installing', version: '1.1.1', build: 58 });
  });

  it('arms install-on-quit when the user started working', async () => {
    const { d, states } = deps({ edits: () => 3 });
    await expect(runLaunchUpdate(d)).resolves.toBe('ready');
    expect(d.arm).toHaveBeenCalledWith(true);
    expect(d.install).not.toHaveBeenCalled();
    expect(states.at(-1)).toMatchObject({ phase: 'ready', build: 58 });
  });

  it('stays silent when the check fails', async () => {
    const { d, states } = deps({ check: vi.fn(async () => Promise.reject(new Error('offline'))) });
    await expect(runLaunchUpdate(d)).resolves.toBe('idle');
    expect(states.some((s) => s.phase === 'error')).toBe(false);
    expect(d.download).not.toHaveBeenCalled();
  });

  it('stays silent when the download fails', async () => {
    const { d, states } = deps({ download: vi.fn(async () => Promise.reject(new Error('reset'))) });
    await expect(runLaunchUpdate(d)).resolves.toBe('idle');
    expect(states.some((s) => s.phase === 'error')).toBe(false);
    expect(d.install).not.toHaveBeenCalled();
  });

  it('does nothing when signed updates are not set up', async () => {
    const { d } = deps({ status: vi.fn(async () => ({ ...STATUS, signed_feed: false })) });
    await expect(runLaunchUpdate(d)).resolves.toBe('idle');
    expect(d.check).not.toHaveBeenCalled();
  });

  it('reports a paused updater without checking', async () => {
    const { d, states } = deps({ status: vi.fn(async () => ({ ...STATUS, paused: true })) });
    await expect(runLaunchUpdate(d)).resolves.toBe('paused');
    expect(d.check).not.toHaveBeenCalled();
    expect(states.at(-1)?.phase).toBe('paused');
  });

  it('only notifies when automatic installs are off', async () => {
    const { d, states } = deps({ autoInstall: false });
    await expect(runLaunchUpdate(d)).resolves.toBe('idle');
    expect(d.check).toHaveBeenCalled();
    expect(d.download).not.toHaveBeenCalled();
    expect(states.at(-1)).toMatchObject({ phase: 'idle', version: '1.1.1', build: 58 });
  });

  it('finds nothing to do when there is no newer build', async () => {
    const { d, states } = deps({ check: vi.fn(async () => null) });
    await expect(runLaunchUpdate(d)).resolves.toBe('idle');
    expect(d.download).not.toHaveBeenCalled();
    expect(states.at(-1)).toEqual({ phase: 'idle' });
  });

  it('clears the overlay and reports an error when the install fails', async () => {
    const { d, states } = deps({ install: vi.fn(async () => Promise.reject(new Error('pkexec cancelled'))) });
    await expect(runLaunchUpdate(d)).resolves.toBe('error');
    expect(states.at(-1)).toMatchObject({ phase: 'error', error: 'pkexec cancelled' });
  });

  it('saves the project before installing', async () => {
    const order: string[] = [];
    const { d } = deps({
      save: vi.fn(async () => void order.push('save')),
      install: vi.fn(async () => void order.push('install')),
    });
    await runLaunchUpdate(d);
    expect(order).toEqual(['save', 'install']);
  });
});
