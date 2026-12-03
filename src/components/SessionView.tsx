import type React from 'react';
import { useT } from '../i18n/useT';
import { sessionGrid, useApp } from '../store';
import type { MenuItem } from '../model/types';
import { FOLLOW_BARS, FOLLOW_KINDS, type FollowAction, type FollowKind } from '../model/session';

const FOLLOW_LABELS: Record<FollowKind, string> = {
  next: 'Next',
  previous: 'Previous',
  first: 'First',
  random: 'Random',
  other: 'Any other',
  again: 'Play again',
  stop: 'Stop',
};

const FOLLOW_ICONS: Record<FollowKind, string> = {
  next: '↓',
  previous: '↑',
  first: '⤒',
  random: '⚄',
  other: '⇄',
  again: '↻',
  stop: '■',
};

const QUANTIZE: { steps: number; label: string }[] = [
  { steps: 16, label: '1 bar' },
  { steps: 4, label: 'Beat' },
  { steps: 1, label: '1/16' },
];

/**
 * Session view: a clip launcher. Columns are Playlist tracks, rows are scenes,
 * and each slot holds a pattern. Click a slot to launch it on the next bar
 * (or beat), click a scene to launch its whole row.
 */
export function SessionView() {
  const t = useT();
  const project = useApp((s) => s.project);
  const live = useApp((s) => s.session);
  const sessionMode = useApp((s) => s.transport.sessionMode);
  const playing = useApp((s) => s.transport.playing);
  const openMenu = useApp((s) => s.openMenu);
  const grid = sessionGrid(project);
  const running = playing && sessionMode;
  const capture = useApp((s) => s.sessionCapture);

  const followMenu = (track: number, scene: number): MenuItem[] => {
    const current = grid.follow[track]?.[scene] ?? null;
    const set = (follow: FollowAction | null) => useApp.getState().setSessionFollow(track, scene, follow);
    return [
      { label: t('Keep looping'), checked: !current, onClick: () => set(null) },
      { separator: true },
      ...FOLLOW_KINDS.map((action) => ({
        label: `${FOLLOW_ICONS[action]}  ${t(FOLLOW_LABELS[action])}`,
        checked: current?.action === action,
        onClick: () => set({ action, bars: current?.bars ?? 4 }),
      })),
      { separator: true },
      ...FOLLOW_BARS.map((bars) => ({
        label: t('After {count} bars', { count: bars }),
        checked: current?.bars === bars,
        disabled: !current,
        onClick: () => current && set({ ...current, bars }),
      })),
    ];
  };

  const patternMenu = (track: number, scene: number, current: string | null): MenuItem[] => [
    ...project.patterns.map((pattern) => ({
      label: pattern.name,
      checked: pattern.id === current,
      onClick: () => useApp.getState().assignSessionSlot(track, scene, pattern.id),
    })),
    ...(current
      ? [
          { separator: true },
          { label: t('Follow action'), submenu: followMenu(track, scene) },
          {
            label: t('Edit in Piano roll'),
            onClick: () => {
              useApp.getState().selectPattern(current);
              useApp.getState().setUI({ tab: 'pianoroll' });
            },
          },
          { label: t('Clear slot'), danger: true, onClick: () => useApp.getState().assignSessionSlot(track, scene, null) },
        ]
      : []),
  ];

  const showMenu = (e: React.MouseEvent, track: number, scene: number, current: string | null) => {
    e.preventDefault();
    openMenu(e.clientX, e.clientY, patternMenu(track, scene, current));
  };

  return (
    <div className="session-view" data-tour="session">
      <div className="session-toolbar">
        <label className="session-quantize">
          {t('Launch')}
          <select
            className="select"
            aria-label={t('Launch quantize')}
            value={grid.quantize}
            onChange={(e) => useApp.getState().setSessionQuantize(Number(e.target.value))}
          >
            {QUANTIZE.map((q) => (
              <option key={q.steps} value={q.steps}>
                {t(q.label)}
              </option>
            ))}
          </select>
        </label>
        <button className="btn ghost small" onClick={() => useApp.getState().addSessionScene()}>
          + {t('Scene')}
        </button>
        <button className="btn ghost small" disabled={!running} onClick={() => useApp.getState().stopSession()}>
          ■ {t('Stop all clips')}
        </button>
        <button
          className={`btn small ${capture.armed ? 'session-capture armed' : 'ghost session-capture'}`}
          aria-pressed={capture.armed}
          title={t('Record what you launch into the Playlist. The take is written when you stop.')}
          onClick={() => useApp.getState().toggleSessionCapture()}
        >
          ● {t('Capture to Playlist')}
          {capture.armed && capture.spans.length > 0 && <span className="session-capture-count">{capture.spans.length}</span>}
        </button>
        <span className="hinttext">
          {t('Click a slot to launch it, right-click to choose its pattern or follow action. Launches wait for the next bar or beat.')}
        </span>
      </div>
      <div
        className="session-grid"
        role="grid"
        aria-label={t('Session clips')}
        style={{ gridTemplateColumns: `repeat(${project.tracks.length}, minmax(110px, 1fr)) 96px` }}
      >
        {project.tracks.map((track) => (
          <div key={track.id} className="session-head" role="columnheader" style={{ ['--track-color' as string]: track.color }}>
            {track.name}
          </div>
        ))}
        <div className="session-head" role="columnheader">
          {t('Scenes')}
        </div>

        {Array.from({ length: grid.scenes }, (_, scene) => (
          <div key={scene} className="session-row" role="row">
            {project.tracks.map((track, index) => {
              const id = grid.slots[index]?.[scene] ?? null;
              const pattern = id ? project.patterns.find((p) => p.id === id) : undefined;
              const active = running && live.active[index]?.pattern === id && Boolean(id);
              const queued = running && Boolean(id) && live.queued[index] === id;
              if (!pattern) {
                return (
                  <button
                    key={track.id}
                    role="gridcell"
                    className="session-slot empty"
                    aria-label={t('Empty slot, {track} scene {scene}', { track: track.name, scene: scene + 1 })}
                    onClick={(e) => showMenu(e, index, scene, null)}
                    onContextMenu={(e) => showMenu(e, index, scene, null)}
                  >
                    +
                  </button>
                );
              }
              const follow = grid.follow[index]?.[scene] ?? null;
              return (
                <button
                  key={track.id}
                  role="gridcell"
                  className={`session-slot ${active ? 'playing' : ''} ${queued ? 'queued' : ''}`}
                  style={{ ['--slot-color' as string]: pattern.color }}
                  aria-pressed={active}
                  title={t('Launch {pattern}', { pattern: pattern.name })}
                  aria-label={t('Launch {pattern}', { pattern: pattern.name })}
                  onClick={() => useApp.getState().launchSessionSlot(index, scene)}
                  onContextMenu={(e) => showMenu(e, index, scene, pattern.id)}
                >
                  <span className="session-play" aria-hidden="true">
                    {active ? '▶' : queued ? '◷' : '▷'}
                  </span>
                  {pattern.name}
                  {follow && (
                    <span
                      className="session-follow"
                      title={t('Follow action: {action} after {count} bars', {
                        action: t(FOLLOW_LABELS[follow.action]),
                        count: follow.bars,
                      })}
                    >
                      {FOLLOW_ICONS[follow.action]} {follow.bars}
                    </span>
                  )}
                </button>
              );
            })}
            <button
              className="session-slot scene"
              aria-label={t('Launch scene {scene}', { scene: scene + 1 })}
              onClick={() => useApp.getState().launchSessionScene(scene)}
            >
              ▶ {scene + 1}
            </button>
          </div>
        ))}

        {project.tracks.map((track, index) => {
          const busy = running && (live.active[index] || live.queued[index]);
          return (
            <button
              key={track.id}
              className={`session-stop ${running && live.queued[index] === null ? 'queued' : ''}`}
              disabled={!busy}
              aria-label={t('Stop {track}', { track: track.name })}
              onClick={() => useApp.getState().stopSessionTrack(index)}
            >
              ■
            </button>
          );
        })}
        <div />
      </div>
    </div>
  );
}
