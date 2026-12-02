import { useT } from '../i18n/useT';
import { useMemo, useState, useSyncExternalStore } from 'react';
import { useApp } from '../store';
import {
  capture,
  clear,
  getSnapshots,
  remove,
  restore,
  subscribe,
  type Snapshot,
} from '../lib/snapshots';
import { diffProjects, type DiffCode, type DiffEntry } from '../lib/projectDiff';
import { IconWave } from '../ui/icons';

type Translate = (key: string, vars?: Record<string, string | number>) => string;

/**
 * Sentence templates for each diff code. Written as literal t() calls so the
 * locale coverage test sees every one of them.
 */
function diffTemplates(t: Translate): Record<DiffCode, string> {
  return {
    projectRenamed: t('Project renamed: {from} → {to}'),
    tempo: t('Tempo {from} → {to} BPM'),
    swing: t('Swing {from}% → {to}%'),
    timeSignature: t('Time signature {from} → {to}'),
    master: t('Master level {from} → {to} dB'),
    channelAdded: t('Channel added: {name}'),
    channelRemoved: t('Channel removed: {name}'),
    channelRenamed: t('Channel renamed: {from} → {to}'),
    channelInstrument: t('Channel {name}: instrument {from} → {to}'),
    channelLevel: t('Channel {name}: level, pan or routing changed'),
    channelMuteSolo: t('Channel {name}: mute or solo changed'),
    patternAdded: t('Pattern added: {name}'),
    patternRemoved: t('Pattern removed: {name}'),
    patternRenamed: t('Pattern renamed: {from} → {to}'),
    patternNotes: t('Pattern {name}: notes edited ({from} → {to})'),
    patternLength: t('Pattern {name}: {from} → {to} bars'),
    trackAdded: t('Track added: {name}'),
    trackRemoved: t('Track removed: {name}'),
    trackRenamed: t('Track renamed: {from} → {to}'),
    patternClipCount: t('Pattern clips: {from} → {to}'),
    patternClipsMoved: t('Pattern clips moved or resized: {count}'),
    audioClipCount: t('Audio clips: {from} → {to}'),
    audioClipsMoved: t('Audio clips moved, trimmed or faded: {count}'),
    audioClipsProcessed: t('Audio clips processed: {count}'),
    markerCount: t('Markers: {from} → {to}'),
    stripAdded: t('Mixer strip added: {name}'),
    stripRemoved: t('Mixer strip removed: {name}'),
    stripEffects: t('Mixer strip {name}: effects changed ({from} → {to})'),
    stripMix: t('Mixer strip {name}: level, pan, routing or sends changed'),
  };
}

function render(template: string, vars: DiffEntry['vars']): string {
  return template.replace(/\{(\w+)\}/g, (match, key: string) => {
    if (!(key in vars)) return match;
    const value = vars[key];
    return typeof value === 'number' && !Number.isFinite(value) ? '−∞' : String(value);
  });
}

/**
 * Named project snapshots. Undo is for the last few moves; this panel is for
 * "the version from ten minutes ago, before I changed the drums" and survives a
 * long detour. Snapshots are in memory for this session. Compare lists what
 * changed between a snapshot and the project as it is now.
 */
export function HistoryPanel() {
  const t = useT();
  const entries = useSyncExternalStore(subscribe, getSnapshots, getSnapshots);
  const project = useApp((s) => s.project);
  const patchProject = useApp((s) => s.patchProject);
  const toast = useApp((s) => s.toast);
  const [comparing, setComparing] = useState<string | null>(null);

  const templates = useMemo(() => diffTemplates(t), [t]);
  const compared = entries.find((entry) => entry.id === comparing);
  const diff = useMemo(
    () => (compared ? diffProjects(compared.project, project) : []),
    [compared, project],
  );

  const take = () => {
    capture(project, 'Manual');
    toast(t('Snapshot saved'));
  };

  const apply = (entry: Snapshot) => {
    const next = restore(entry.id);
    if (!next) return;
    patchProject((p) => {
      Object.assign(p, next);
    });
    setComparing(null);
    toast(t('Restored the snapshot from {time}', { time: new Date(entry.at).toLocaleTimeString() }));
  };

  return (
    <div className="changelog">
      <div className="cl-head">
        <div>
          <div className="cl-eyebrow">{t('History')}</div>
          <h2>{t('Project snapshots')}</h2>
          <p className="cl-sub">
            {entries.length === 0
              ? t('Nothing captured yet. One is taken automatically as you edit, or save one now.')
              : t('{count} saved. Restoring never touches the undo stack.', { count: entries.length })}
          </p>
        </div>
        <div className="cl-actions">
          <button className="btn ghost small" onClick={take}>
            <IconWave size={12} /> {t('Capture now')}
          </button>
          <button
            className="btn ghost small"
            onClick={() => {
              clear();
              setComparing(null);
              toast(t('Snapshots cleared'));
            }}
            disabled={entries.length === 0}
          >
            {t('Clear all')}
          </button>
        </div>
      </div>

      {entries.length === 0 ? (
        <p className="cl-sub">{t('Snapshots stay in memory for this session.')}</p>
      ) : (
        <ul className="cl-list">
          {entries.map((entry) => (
            <li key={entry.id} className="cl-group">
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <b style={{ minWidth: 86 }}>{new Date(entry.at).toLocaleTimeString()}</b>
                <span className="cl-sub">{entry.label}</span>
                <span style={{ flex: 1 }} />
                <button
                  className={`btn small ${comparing === entry.id ? 'primary' : 'ghost'}`}
                  aria-expanded={comparing === entry.id}
                  onClick={() => setComparing(comparing === entry.id ? null : entry.id)}
                >
                  {t('Compare')}
                </button>
                <button className="btn ghost small" onClick={() => apply(entry)}>
                  {t('Restore')}
                </button>
                <button
                  className="btn ghost small"
                  onClick={() => {
                    if (comparing === entry.id) setComparing(null);
                    remove(entry.id);
                  }}
                >
                  {t('Delete')}
                </button>
              </div>
              {comparing === entry.id && (
                <div className="history-diff" role="region" aria-label={t('Changes since this snapshot')}>
                  <div className="cl-sub">{t('Changes since this snapshot')}</div>
                  {diff.length === 0 ? (
                    <p className="cl-sub">{t('No differences: the project is the same as this snapshot.')}</p>
                  ) : (
                    <ul>
                      {diff.map((change, i) => (
                        <li key={i}>{render(templates[change.code], change.vars)}</li>
                      ))}
                    </ul>
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
